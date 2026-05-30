//! API France Travail (offres d'emploi).
//! Doc : https://francetravail.io/produits-partages/catalogue/offres-emploi

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::{config::AppConfig, error::AppResult};

/// Issue de l'enrichissement France Travail, distincte pour tracer la provenance (spec 06).
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FranceTravailOutcome {
    /// Pas de credentials configures : aucun appel reseau n'a ete fait.
    NotQueried,
    /// Source interrogee, mais aucune offre rattachee a l'entreprise.
    NoMatch,
    /// Source interrogee, au moins une offre rattachee a l'entreprise.
    Matched,
}

/// Signaux talent et AI derives des offres France Travail rattachees a l'entreprise.
#[derive(Debug, Serialize, Deserialize)]
pub struct FranceTravailSignals {
    /// Etat d'interrogation de la source (non interroge, sans resultat, avec resultat).
    pub outcome: FranceTravailOutcome,
    /// Volume total d'offres lu dans le header Content-Range (toutes offres du nom recherche).
    pub total_offers: u32,
    /// Offres effectivement rattachees a l'entreprise (par SIRET ou nom normalise).
    pub matched_offers: u32,
    /// Nombre d'offres rattachees orientees AI.
    pub ai_offers_count: u32,
    /// Nombre d'offres rattachees orientees data.
    pub data_offers_count: u32,
    /// Mots-cles AI reperes dans les offres rattachees.
    pub keywords_found: Vec<String>,
    /// Confiance du rattachement : "siret" (fort) ou "name" (faible). None si NotQueried ou NoMatch.
    pub match_confidence: Option<String>,
}

impl Default for FranceTravailSignals {
    fn default() -> Self {
        FranceTravailSignals {
            outcome: FranceTravailOutcome::NotQueried,
            total_offers: 0,
            matched_offers: 0,
            ai_offers_count: 0,
            data_offers_count: 0,
            keywords_found: Vec::new(),
            match_confidence: None,
        }
    }
}

/// Jeton OAuth2 en cache, avec son instant d'expiration effectif (marge deduite).
///
/// Le `Debug` est implemente manuellement pour ne jamais fuiter le jeton dans les logs.
pub struct TokenCache {
    /// Jeton d'acces Bearer. Jamais journalise ni expose en Debug.
    pub access_token: String,
    /// Instant au-dela duquel le jeton est considere perime (expires_in moins une marge).
    pub expires_at: Instant,
}

impl fmt::Debug for TokenCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenCache")
            .field("access_token", &"***")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// Etat partage du cache de jeton, porte par AppState et accessible de maniere concurrente.
pub type SharedTokenCache = Arc<RwLock<Option<TokenCache>>>;

/// Marge de securite avant l'expiration reelle du jeton, en secondes.
///
/// On renouvelle des `expires_in - 60s` pour ne jamais presenter un jeton qui
/// expirerait pendant l'appel de recherche (plan section "Cache du jeton OAuth").
const TOKEN_EXPIRY_MARGIN_SECS: u64 = 60;

/// Timeout applique a l'appel d'obtention du jeton (convention CLAUDE.md : 3 secondes).
const TOKEN_TIMEOUT: Duration = Duration::from_secs(3);

/// Scope OAuth EXACT attendu par France Travail pour l'API offres d'emploi.
///
/// Les deux valeurs sont separees par une seule espace, dans un meme champ `scope`.
/// C'est un piege classique : deux champs distincts ou une virgule sont refuses.
const OAUTH_SCOPE: &str = "api_offresdemploiv2 o2dsoffre";

/// Reponse de l'endpoint OAuth2 client_credentials.
///
/// Desérialisation defensive : `token_type` et `scope` sont ignores car non requis.
#[derive(Deserialize)]
struct TokenResponse {
    /// Jeton d'acces Bearer.
    access_token: String,
    /// Duree de vie du jeton en secondes, telle qu'annoncee par le serveur.
    expires_in: u64,
}

/// Construit les parametres form-urlencoded du POST OAuth2 client_credentials.
///
/// Fonction pure isolee pour tester le scope EXACT et la presence des credentials
/// sans aucun appel reseau. `client_id` et `client_secret` ne sont inclus que
/// lorsqu'ils sont configures.
fn token_form_params(config: &AppConfig) -> Vec<(&'static str, String)> {
    let mut params = vec![
        ("grant_type", "client_credentials".to_string()),
        ("scope", OAUTH_SCOPE.to_string()),
    ];
    if let Some(id) = &config.france_travail_client_id {
        params.push(("client_id", id.clone()));
    }
    if let Some(secret) = &config.france_travail_client_secret {
        params.push(("client_secret", secret.clone()));
    }
    params
}

/// Obtient un nouveau jeton OAuth2 via le flux client_credentials.
///
/// POST form-urlencoded vers le host d'authentification, avec le realm partenaire
/// et le scope EXACT. Timeout de 3 secondes. Ne journalise jamais le `client_secret`
/// ni l'`access_token` : seul le statut HTTP peut etre tracé.
async fn fetch_token(http: &reqwest::Client, config: &AppConfig) -> AppResult<TokenCache> {
    let url = format!(
        "{}/connexion/oauth2/access_token?realm=%2Fpartenaire",
        config.france_travail_auth_base
    );

    let resp = http
        .post(&url)
        .form(&token_form_params(config))
        .timeout(TOKEN_TIMEOUT)
        .send()
        .await?;

    let status = resp.status();
    tracing::debug!(status = %status, "France Travail : reponse OAuth recue");

    let token: TokenResponse = resp.json().await?;

    let ttl = token.expires_in.saturating_sub(TOKEN_EXPIRY_MARGIN_SECS);
    Ok(TokenCache {
        access_token: token.access_token,
        expires_at: Instant::now() + Duration::from_secs(ttl),
    })
}

/// Retourne un jeton valide, depuis le cache ou en le renouvelant si besoin.
///
/// Strategie non bloquante (plan section "Flux principal") :
/// 1. read lock : si un jeton non perime est en cache, le rendre sans reseau ni ecriture.
/// 2. sinon write lock, RE-verifier (un autre futur a pu renouveler entre temps),
///    et si toujours perime appeler `fetch_token` puis stocker le resultat.
///
/// Aucun garde n'est tenu a travers un `await` hors du `RwLock` asynchrone de Tokio.
async fn ensure_token(
    http: &reqwest::Client,
    config: &AppConfig,
    cache: &SharedTokenCache,
) -> AppResult<String> {
    // Cas chaud : lecture concurrente, aucune ecriture ni appel reseau.
    {
        let guard = cache.read().await;
        if let Some(tc) = guard.as_ref() {
            if tc.expires_at > Instant::now() {
                return Ok(tc.access_token.clone());
            }
        }
    }

    // Cas froid : renouvellement sous write lock, avec re-verification.
    let mut guard = cache.write().await;
    if let Some(tc) = guard.as_ref() {
        if tc.expires_at > Instant::now() {
            return Ok(tc.access_token.clone());
        }
    }

    let fresh = fetch_token(http, config).await?;
    let token = fresh.access_token.clone();
    *guard = Some(fresh);
    Ok(token)
}

/// Reponse de l'endpoint de recherche d'offres.
///
/// Desérialisation defensive : le tableau `resultats` peut etre absent
/// (cle manquante ou corps inattendu). Aucun champ n'est suppose present.
#[derive(Debug, Deserialize)]
struct OffersResponse {
    /// Liste des offres retournees. Absente si la cle `resultats` manque.
    #[serde(default)]
    resultats: Option<Vec<Offer>>,
}

/// Offre d'emploi telle que retournee par France Travail.
///
/// Tous les champs sont optionnels : `intitule`, `description`, `entreprise`
/// (et au-dela) sont frequemment absents ou nuls cote API (note de recherche,
/// section "Pieges"). Ne jamais supposer leur presence.
#[derive(Debug, Deserialize)]
struct Offer {
    /// Titre du poste. Cle pour detecter les metiers data / ML / AI.
    #[serde(default)]
    intitule: Option<String>,
    /// Texte libre de l'offre. Cle pour detecter LLM, RAG, MLOps, etc.
    #[serde(default)]
    description: Option<String>,
    /// Bloc employeur, souvent partiel ou absent.
    #[serde(default)]
    entreprise: Option<OfferEntreprise>,
}

/// Bloc employeur d'une offre. Tous les champs sont optionnels.
#[derive(Debug, Deserialize)]
struct OfferEntreprise {
    /// Nom de l'employeur, base du rattachement faible par nom normalise.
    #[serde(default)]
    nom: Option<String>,
    /// SIRET de l'employeur, base du rattachement fort. Frequemment absent.
    #[serde(default)]
    siret: Option<String>,
}

/// Confiance du rattachement d'une offre a l'entreprise auditee.
///
/// Type interne typé plutot qu'une `String` libre, pour fermer la porte aux
/// fautes de frappe (revue SUG-03). Le champ public
/// `FranceTravailSignals.match_confidence` reste une `Option<String>` et sera
/// rempli via `as_str().to_string()` au cablage (T-07-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchConfidence {
    /// Rattachement fort : le SIRET de l'offre porte le SIREN de l'entreprise.
    Siret,
    /// Rattachement faible : seuls les noms normalises concordent.
    Name,
}

impl MatchConfidence {
    /// Rend la valeur stable attendue dans le blob JSON : "siret" ou "name".
    fn as_str(&self) -> &'static str {
        match self {
            MatchConfidence::Siret => "siret",
            MatchConfidence::Name => "name",
        }
    }
}

/// Formes juridiques retirees du nom avant comparaison, en mots entiers.
///
/// On ne supprime jamais une sous-chaine au milieu d'un mot (ex : le "sa" de
/// "salon" est preserve), la comparaison se faisant token par token.
const LEGAL_FORMS: &[&str] = &["sas", "sasu", "sarl", "sa", "sci", "eurl"];

/// Normalise une raison sociale pour comparer deux noms d'entreprise.
///
/// Met en minuscules, retire les accents FR courants, supprime la ponctuation
/// parasite, retire les formes juridiques (SAS, SASU, SARL, SA, SCI, EURL) en
/// tant que mots entiers, et normalise les espaces multiples. Le resultat est
/// trim et separe par des espaces simples.
///
/// ```ignore
/// assert_eq!(normalize_name("Lunatech SAS"), normalize_name("LUNATECH"));
/// ```
/// Retire les accents FR courants d'une chaine, sans toucher a la casse.
///
/// Table unique partagee par `normalize_name` et le matching de mots-cles, pour
/// ne pas dupliquer la correspondance accent vers lettre de base. Les caracteres
/// non accentues sont laisses inchanges.
fn deaccent(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' | 'ä' => 'a',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

fn normalize_name(raw: &str) -> String {
    // Minuscules + retrait des accents FR courants (meme table que deaccent).
    let lowered = deaccent(&raw.to_lowercase());

    // La ponctuation devient un separateur : on tokenise sur tout ce qui n'est
    // ni alphanumerique ni espace, ce qui absorbe aussi les espaces multiples.
    lowered
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .filter(|token| !LEGAL_FORMS.contains(token))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Rattache les offres a l'entreprise auditee par SIRET puis par nom normalise.
///
/// Pour chaque offre : match FORT si `entreprise.siret` est present et que ses
/// 9 premiers caracteres egalent `siren` ; sinon match FAIBLE si
/// `normalize_name(entreprise.nom) == normalize_name(company_name)` ; sinon
/// l'offre est ignoree. Toute absence (entreprise, nom, siret) est geree sans
/// panique.
///
/// Confiance globale : la presence d'au moins un match par SIRET prime, la
/// confiance est alors `Siret` (plan, section "Flux principal"). S'il n'y a que
/// des matchs par nom, la confiance est `Name`. Sans aucune offre rattachee, on
/// retourne `(vec![], None)`. Les offres sont empruntees pour eviter des clones.
fn attach_to_company<'a>(
    offers: &'a [Offer],
    siren: &str,
    company_name: &str,
) -> (Vec<&'a Offer>, Option<MatchConfidence>) {
    let target_name = normalize_name(company_name);

    let mut matched: Vec<&Offer> = Vec::new();
    let mut has_siret_match = false;

    for offer in offers {
        let Some(entreprise) = offer.entreprise.as_ref() else {
            continue;
        };

        // Match fort par SIRET : get(..9) gere proprement un siret plus court.
        let siret_match = entreprise
            .siret
            .as_deref()
            .and_then(|s| s.get(..9))
            .is_some_and(|prefix| prefix == siren);

        if siret_match {
            matched.push(offer);
            has_siret_match = true;
            continue;
        }

        // Match faible par nom normalise. Un nom cible vide (raison sociale
        // reduite a une forme juridique apres normalisation) est ecarte : sinon
        // toute offre dont le nom se normalise aussi en chaine vide serait
        // rattachee a tort, ce qui inventerait un signal que la spec proscrit.
        let name_match = !target_name.is_empty()
            && entreprise
                .nom
                .as_deref()
                .is_some_and(|nom| normalize_name(nom) == target_name);

        if name_match {
            matched.push(offer);
        }
    }

    if matched.is_empty() {
        return (matched, None);
    }

    let confidence = if has_siret_match {
        MatchConfidence::Siret
    } else {
        MatchConfidence::Name
    };

    (matched, Some(confidence))
}

/// Timeout applique a l'appel de recherche d'offres (convention CLAUDE.md : 3 secondes).
const SEARCH_TIMEOUT: Duration = Duration::from_secs(3);

/// Fenetre de pagination demandee : les 150 premieres offres (base zero).
///
/// Le maximum autorise par l'API est 150 resultats par requete (note de recherche,
/// section "Parametres de query").
const SEARCH_RANGE: &str = "0-149";

/// Extrait le volume total d'offres du header `Content-Range`.
///
/// Le header a la forme `offres 0-149/300749` : le nombre apres le `/` est le
/// total fiable (note de recherche, section "Pagination et code HTTP 206").
/// Fonction pure isolee pour etre testable sans reseau. Retourne `None` si le
/// format est inattendu, sans jamais paniquer.
fn parse_content_range_total(header_value: &str) -> Option<u32> {
    header_value.rsplit('/').next()?.trim().parse::<u32>().ok()
}

/// Recherche les offres d'emploi correspondant a un nom d'entreprise.
///
/// GET vers le host data `/partenaire/offresdemploi/v2/offres/search`, avec
/// `motsCles` et `range`, et le jeton Bearer en en-tete. Timeout de 3 secondes.
/// Les statuts 200 et 206 (Partial Content) sont traites comme des succes
/// (note de recherche, section "Pagination et code HTTP 206") ; tout autre
/// statut remonte une erreur, degradee plus haut en T-07-07.
///
/// Le volume total est lu dans le header `Content-Range` (source fiable), avec
/// repli sur la taille de la liste si le header est absent ou malforme. Le jeton
/// n'est jamais journalise : seuls le statut HTTP et le nombre de resultats le sont.
async fn search_offers(
    http: &reqwest::Client,
    config: &AppConfig,
    token: &str,
    company_name: &str,
) -> AppResult<(Vec<Offer>, u32)> {
    let url = format!(
        "{}/partenaire/offresdemploi/v2/offres/search",
        config.france_travail_base
    );

    let resp = http
        .get(&url)
        .query(&[("motsCles", company_name), ("range", SEARCH_RANGE)])
        .header("Authorization", format!("Bearer {}", token))
        .timeout(SEARCH_TIMEOUT)
        .send()
        .await?;

    let status = resp.status();
    tracing::debug!(status = %status, "France Travail : reponse recherche recue");

    if status != reqwest::StatusCode::OK && status != reqwest::StatusCode::PARTIAL_CONTENT {
        // Statut non 200/206 : erreur degradee gracieusement plus haut (T-07-07).
        // On reutilise la variante interne existante, aucune nouvelle variante requise (plan).
        return Err(crate::error::AppError::Internal(anyhow::anyhow!(
            "France Travail recherche : statut inattendu {}",
            status
        )));
    }

    // Lire le header AVANT de consommer le corps (resp est consomme par json()).
    let total_from_header = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_range_total);

    let body: OffersResponse = resp.json().await?;
    let offers = body.resultats.unwrap_or_default();
    let total = total_from_header.unwrap_or(offers.len() as u32);

    tracing::debug!(
        results = offers.len(),
        total,
        "France Travail : offres desérialisees"
    );

    Ok((offers, total))
}

const AI_KEYWORDS: &[&str] = &[
    "machine learning",
    "deep learning",
    "data scientist",
    "ml engineer",
    "ai engineer",
    "intelligence artificielle",
    "llm",
    "rag",
    "mlops",
    "natural language processing",
    "nlp",
    "computer vision",
];

/// Point d'entree de l'enrichissement France Travail.
///
/// Court-circuit immediat sans aucun appel reseau si les credentials OAuth ne
/// sont pas configures (`client_id` ou `client_secret` absent) : on retourne
/// alors `outcome == NotQueried` (plan, section "Flux principal / offers_for").
///
/// Sinon, le flux est : obtention d'un jeton OAuth en cache (`ensure_token`),
/// recherche des offres par nom (`search_offers`), rattachement a l'entreprise
/// par SIRET puis nom normalise (`attach_to_company`), et derivation des signaux
/// talent et AI (`derive_signals`). Trois issues distinctes sont exposees :
/// `NotQueried`, `NoMatch` (interroge sans offre rattachee) et `Matched`.
///
/// Les pannes reseau, expirations, statuts non 200/206 et erreurs de
/// desérialisation remontent via `?` et sont neutralisees en `null` par
/// `enrich.rs` (`.ok()`), conformement a la degradation gracieuse du projet
/// (plan, section "Erreurs"). L'audit aboutit toujours. Le jeton et le secret ne
/// sont jamais journalises : seuls le statut, le nombre de resultats et l'issue
/// peuvent l'etre.
pub async fn offers_for(
    http: &reqwest::Client,
    config: &AppConfig,
    cache: &SharedTokenCache,
    company_name: &str,
    siren: &str,
) -> AppResult<FranceTravailSignals> {
    // Court-circuit : sans credentials complets, aucun appel reseau n'est tente.
    if config.france_travail_client_id.is_none() || config.france_travail_client_secret.is_none() {
        tracing::debug!("France Travail : credentials absents, source non interrogee");
        return Ok(FranceTravailSignals {
            outcome: FranceTravailOutcome::NotQueried,
            ..Default::default()
        });
    }

    let token = ensure_token(http, config, cache).await?;
    let (offers, total) = search_offers(http, config, &token, company_name).await?;

    let (matched, confidence) = attach_to_company(&offers, siren, company_name);

    if matched.is_empty() {
        tracing::debug!(total, "France Travail : aucune offre rattachee (NoMatch)");
        return Ok(FranceTravailSignals {
            outcome: FranceTravailOutcome::NoMatch,
            total_offers: total,
            matched_offers: 0,
            ..Default::default()
        });
    }

    let (matched_offers, ai_offers_count, data_offers_count, keywords_found) =
        derive_signals(&matched);

    tracing::debug!(
        total,
        matched_offers,
        ai_offers_count,
        "France Travail : offres rattachees (Matched)"
    );

    Ok(FranceTravailSignals {
        outcome: FranceTravailOutcome::Matched,
        total_offers: total,
        matched_offers,
        ai_offers_count,
        data_offers_count,
        keywords_found,
        match_confidence: confidence.map(|c| c.as_str().to_string()),
    })
}

/// Normalise un texte d'offre pour le matching par MOTS ENTIERS.
///
/// Minuscule + desaccentuation (meme table que `normalize_name`) + tokenisation
/// sur tout caractere non alphanumerique, puis rejointe par une seule espace et
/// encadree d'espaces : `" mot1 mot2 ... "`. Cet encadrement permet de tester un
/// mot-cle via `contains(" keyword ")` sans faux positif de sous-chaine : " rag "
/// ne matche pas " garage ", et "data" ne matche pas "mandataire", tout en
/// laissant matcher les mots-cles multi-mots ("machine learning") comme sequence.
fn normalize_for_matching(text: &str) -> String {
    let deaccented = deaccent(&text.to_lowercase());
    let tokens: Vec<&str> = deaccented
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    format!(" {} ", tokens.join(" "))
}

/// Indique si un texte deja normalise (`normalize_for_matching`) contient le
/// mot-cle en tant que mot ou sequence de mots entiers.
///
/// Le mot-cle est suppose deja en minuscules et sans accent (cas des const
/// `AI_KEYWORDS` et `DATA_KEYWORDS`). Le test porte sur `" keyword "` encadre.
fn matches_keyword(normalized_text: &str, keyword: &str) -> bool {
    normalized_text.contains(&format!(" {} ", keyword))
}

/// Compte les mots-cles AI presents dans un texte deja normalise, en mots entiers.
fn count_ai_keywords(normalized_text: &str) -> usize {
    AI_KEYWORDS
        .iter()
        .filter(|k| matches_keyword(normalized_text, k))
        .count()
}

/// Mots-cles data-centriques, plus etroits que `AI_KEYWORDS`.
///
/// Une offre "data" est une offre dont le texte (intitule + description) contient
/// au moins un de ces termes. C'est un sous-ensemble orientation data : certains
/// chevauchent `AI_KEYWORDS` (ex : "data scientist"), donc une offre peut compter
/// a la fois en data ET en AI. A l'inverse, une offre purement AI sans terme data
/// (ex : "ml engineer", "computer vision") compte en AI mais pas en data. Distinct
/// d'`AI_KEYWORDS`, qui n'est jamais modifie.
const DATA_KEYWORDS: &[&str] = &[
    "data scientist",
    "data engineer",
    "data analyst",
    "data",
    "donnees",
];

/// Indique si un texte deja normalise contient au moins un mot-cle data-centrique.
///
/// Matching par mots entiers (via `matches_keyword`) : "data" ne matche donc pas
/// "mandataire", et "donnees" desaccentue dans le texte matche bien "donnees".
fn is_data_offer(normalized_text: &str) -> bool {
    DATA_KEYWORDS
        .iter()
        .any(|k| matches_keyword(normalized_text, k))
}

/// Derive les signaux talent et AI a partir des offres rattachees a l'entreprise.
///
/// Retourne le tuple `(matched_offers, ai_offers_count, data_offers_count, keywords_found)`.
/// Le tuple est prefere a une struct dediee car les quatre valeurs alimentent
/// directement les champs homonymes de `FranceTravailSignals` au cablage (T-07-07).
///
/// Pour chaque offre, le texte d'analyse est `intitule + " " + description` (champs
/// `Option` traites comme vide si `None`), mis en minuscules :
/// - `matched_offers` vaut `matched.len()`.
/// - `ai_offers_count` compte les offres dont le texte matche AU MOINS un mot-cle
///   d'`AI_KEYWORDS` (signal principal du scoring, semantique inchangee), via
///   `count_ai_keywords(..) > 0`.
/// - `data_offers_count` compte les offres "data" au sens de `DATA_KEYWORDS` (notion
///   plus etroite). On a toujours `data_offers_count <= matched_offers`, et data et AI
///   peuvent se recouvrir (une offre "data scientist" compte dans les deux).
/// - `keywords_found` est l'union DEDUPLIQUEE des mots-cles d'`AI_KEYWORDS` reperes a
///   travers toutes les offres, dans l'ordre d'apparition dans `AI_KEYWORDS`.
fn derive_signals(matched: &[&Offer]) -> (u32, u32, u32, Vec<String>) {
    let matched_offers = matched.len() as u32;
    let mut ai_offers_count = 0u32;
    let mut data_offers_count = 0u32;

    // Mots-cles AI vus globalement, pour deduire keywords_found en ordre stable.
    let mut seen = vec![false; AI_KEYWORDS.len()];

    for offer in matched {
        let intitule = offer.intitule.as_deref().unwrap_or("");
        let description = offer.description.as_deref().unwrap_or("");
        // Texte d'analyse normalise une fois (minuscule + desaccentue + mots
        // entiers encadres d'espaces), partage par les trois mesures pour rester
        // coherent et eviter tout faux positif de sous-chaine.
        let text = normalize_for_matching(&format!("{} {}", intitule, description));

        if count_ai_keywords(&text) > 0 {
            ai_offers_count += 1;
        }
        if is_data_offer(&text) {
            data_offers_count += 1;
        }

        for (idx, keyword) in AI_KEYWORDS.iter().enumerate() {
            if matches_keyword(&text, keyword) {
                seen[idx] = true;
            }
        }
    }

    // Ordre stable : on parcourt AI_KEYWORDS et on ne garde que les mots-cles vus.
    let keywords_found = AI_KEYWORDS
        .iter()
        .enumerate()
        .filter(|(idx, _)| seen[*idx])
        .map(|(_, k)| k.to_string())
        .collect();

    (
        matched_offers,
        ai_offers_count,
        data_offers_count,
        keywords_found,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Config minimale de test, surchargeable par le test appelant.
    fn config_test() -> AppConfig {
        AppConfig {
            binding_address: "0.0.0.0:3000".parse().expect("adresse de test valide"),
            database_url: "sqlite::memory:".into(),
            insee_api_base: String::new(),
            insee_api_key: None,
            recherche_entreprises_base: String::new(),
            annuaire_entreprises_base: String::new(),
            france_travail_base: String::new(),
            france_travail_auth_base: String::new(),
            france_travail_client_id: None,
            france_travail_client_secret: None,
            bodacc_base: String::new(),
            github_api_base: String::new(),
            github_token: None,
            company_name: "Lunatech".into(),
            company_primary_color: "#0B5FFF".into(),
            company_secondary_color: "#FFD43B".into(),
        }
    }

    #[test]
    fn token_form_params_contient_le_scope_exact_et_les_credentials() {
        let mut config = config_test();
        config.france_travail_client_id = Some("mon-id".into());
        config.france_travail_client_secret = Some("mon-secret".into());

        let params = token_form_params(&config);

        assert!(params.contains(&("scope", "api_offresdemploiv2 o2dsoffre".to_string())));
        assert!(params.contains(&("grant_type", "client_credentials".to_string())));
        assert!(params.contains(&("client_id", "mon-id".to_string())));
        assert!(params.contains(&("client_secret", "mon-secret".to_string())));
    }

    #[test]
    fn token_form_params_omet_les_credentials_absents() {
        let config = config_test();
        let params = token_form_params(&config);

        assert!(params.iter().all(|(k, _)| *k != "client_id"));
        assert!(params.iter().all(|(k, _)| *k != "client_secret"));
        // Le scope et le grant_type restent toujours presents.
        assert!(params.contains(&("scope", "api_offresdemploiv2 o2dsoffre".to_string())));
    }

    #[tokio::test]
    async fn ensure_token_reutilise_le_jeton_en_cache_sans_appel_reseau() {
        // Host injoignable : si un appel reseau partait, fetch_token echouerait.
        let mut config = config_test();
        config.france_travail_auth_base = "http://127.0.0.1:1".into();

        let cache: SharedTokenCache = Arc::new(RwLock::new(Some(TokenCache {
            access_token: "jeton-en-cache".into(),
            expires_at: Instant::now() + Duration::from_secs(600),
        })));

        let http = reqwest::Client::new();
        let token = ensure_token(&http, &config, &cache)
            .await
            .expect("le jeton cache doit etre retourne sans appel reseau");

        assert_eq!(token, "jeton-en-cache");
    }

    #[tokio::test]
    async fn ensure_token_jeton_expire_force_la_branche_de_renouvellement() {
        // Jeton perime + host injoignable : la branche write lock part au fetch et echoue.
        let mut config = config_test();
        config.france_travail_auth_base = "http://127.0.0.1:1".into();

        let cache: SharedTokenCache = Arc::new(RwLock::new(Some(TokenCache {
            access_token: "jeton-perime".into(),
            expires_at: Instant::now() - Duration::from_secs(1),
        })));

        let http = reqwest::Client::new();
        let result = ensure_token(&http, &config, &cache).await;

        // Le renouvellement reel est couvert par le mock HTTP en T-07-09 ; ici on
        // verifie seulement que la branche froide tente le fetch (et echoue donc).
        assert!(result.is_err());
    }

    #[test]
    fn debug_du_token_cache_masque_le_jeton() {
        let cache = TokenCache {
            access_token: "secret-abc".into(),
            expires_at: Instant::now(),
        };
        let rendu = format!("{:?}", cache);
        assert!(!rendu.contains("secret-abc"));
        assert!(rendu.contains("***"));
    }

    #[test]
    fn outcome_se_serialise_en_snake_case() {
        assert_eq!(
            serde_json::to_string(&FranceTravailOutcome::NotQueried).unwrap(),
            "\"not_queried\""
        );
        assert_eq!(
            serde_json::to_string(&FranceTravailOutcome::NoMatch).unwrap(),
            "\"no_match\""
        );
        assert_eq!(
            serde_json::to_string(&FranceTravailOutcome::Matched).unwrap(),
            "\"matched\""
        );
    }

    #[test]
    fn signals_par_defaut_sont_non_interroges() {
        let signals = FranceTravailSignals::default();
        assert_eq!(signals.outcome, FranceTravailOutcome::NotQueried);
        assert_eq!(signals.matched_offers, 0);
        assert!(signals.match_confidence.is_none());
    }

    // --- Cablage offers_for (T-07-07) ---

    #[tokio::test]
    async fn offers_for_sans_credentials_ne_fait_aucun_appel_reseau() {
        // Sans client_id ni client_secret, offers_for court-circuite AVANT tout
        // usage du client http : on retourne NotQueried sans toucher au reseau.
        // Le host d'auth pointe sur une adresse injoignable pour garantir qu'un
        // eventuel appel echouerait (le test resterait neanmoins vert car le
        // court-circuit precede toute requete).
        let mut config = config_test();
        config.france_travail_auth_base = "http://127.0.0.1:1".into();
        config.france_travail_base = "http://127.0.0.1:1".into();
        config.france_travail_client_id = None;
        config.france_travail_client_secret = None;

        let cache: SharedTokenCache = Arc::new(RwLock::new(None));
        let http = reqwest::Client::new();

        let signals = offers_for(&http, &config, &cache, "Lunatech", "123456789")
            .await
            .expect("le court-circuit sans credentials doit reussir sans reseau");

        assert_eq!(signals.outcome, FranceTravailOutcome::NotQueried);
        assert_eq!(signals.total_offers, 0);
        assert!(signals.match_confidence.is_none());
    }

    // Les chemins Matched / NoMatch necessitent un mock HTTP : ils ne sont pas
    // testes ici mais couverts par les tests d'integration de T-07-09.

    // --- Desérialisation défensive de TokenResponse (T-07-03, lacune 1) ---

    #[test]
    fn token_response_deserialise_un_json_minimal() {
        // Seuls access_token et expires_in sont requis par le contrat OAuth.
        let json = r#"{"access_token":"x","expires_in":1499}"#;
        let token: TokenResponse =
            serde_json::from_str(json).expect("le JSON minimal doit se desérialiser");
        assert_eq!(token.access_token, "x");
        assert_eq!(token.expires_in, 1499);
    }

    #[test]
    fn token_response_tolere_les_champs_inconnus() {
        // France Travail renvoie token_type et scope : ils doivent etre ignores, pas refuses.
        let json = r#"{
            "access_token":"jeton-abc",
            "expires_in":1499,
            "token_type":"Bearer",
            "scope":"api_offresdemploiv2 o2dsoffre"
        }"#;
        let token: TokenResponse =
            serde_json::from_str(json).expect("les champs inconnus doivent etre toleres");
        assert_eq!(token.access_token, "jeton-abc");
        assert_eq!(token.expires_in, 1499);
    }

    #[test]
    fn token_response_sans_access_token_echoue_proprement() {
        // Absence du champ requis : erreur serde propre, jamais de panic.
        let json = r#"{"expires_in":1499}"#;
        let result: Result<TokenResponse, _> = serde_json::from_str(json);
        assert!(
            result.is_err(),
            "un token sans access_token doit etre rejete par serde"
        );
    }

    #[test]
    fn token_response_sans_expires_in_echoue_proprement() {
        // Absence du champ requis : erreur serde propre, jamais de panic.
        let json = r#"{"access_token":"x"}"#;
        let result: Result<TokenResponse, _> = serde_json::from_str(json);
        assert!(
            result.is_err(),
            "un token sans expires_in doit etre rejete par serde"
        );
    }

    // --- Marge d'expiration (T-07-03, lacune 2) ---

    #[test]
    fn marge_expiration_vaut_60_secondes() {
        // La marge documentee dans le plan (section "Cache du jeton OAuth") est de 60s.
        assert_eq!(TOKEN_EXPIRY_MARGIN_SECS, 60);
    }

    #[test]
    fn marge_expiration_saturating_sub_ne_panique_pas_si_ttl_court() {
        // Reproduit le calcul de ttl de fetch_token pour un expires_in plus petit que la marge.
        // saturating_sub doit ramener a 0, sans soustraction qui paniquerait en debug.
        let expires_in: u64 = 30;
        let ttl = expires_in.saturating_sub(TOKEN_EXPIRY_MARGIN_SECS);
        assert_eq!(
            ttl, 0,
            "un jeton tres court doit etre considere immediatement perime"
        );

        // L'instant calcule reste coherent : now + 0s, jamais un instant dans le passe lointain.
        let now = Instant::now();
        let expires_at = now + Duration::from_secs(ttl);
        assert!(
            expires_at >= now,
            "expires_at ne doit jamais etre anterieur a l'instant de calcul"
        );
        // Avec ttl = 0, le jeton est immediatement traite comme perime par ensure_token.
        assert!(expires_at <= Instant::now());
    }

    // --- Parsing du header Content-Range (T-07-04) ---

    #[test]
    fn parse_content_range_total_extrait_le_total() {
        // Forme nominale documentee : "offres 0-149/300749".
        assert_eq!(
            parse_content_range_total("offres 0-149/300749"),
            Some(300749)
        );
    }

    #[test]
    fn parse_content_range_total_sur_header_vide_ou_malforme_donne_none() {
        // Aucun de ces cas ne doit paniquer ni renvoyer un total errone.
        assert_eq!(parse_content_range_total(""), None);
        assert_eq!(parse_content_range_total("n'importe quoi"), None);
        assert_eq!(parse_content_range_total("offres 0-149/"), None);
    }

    #[test]
    fn parse_content_range_total_zero_est_un_total_legitime() {
        // "aucune offre" est un resultat valide, distinct du format malforme.
        // On doit obtenir Some(0), pas None : le total zero porte une information.
        assert_eq!(parse_content_range_total("offres 0-0/0"), Some(0));
    }

    #[test]
    fn parse_content_range_total_au_dela_de_u32_max_donne_none_sans_troncature() {
        // Point cle : un total qui deborde u32 ne doit jamais etre tronque silencieusement.
        // Le parse u32 echoue donc proprement sur None, sans panic ni valeur fausse.
        assert_eq!(
            parse_content_range_total("offres 0-149/99999999999999"),
            None
        );
        // Juste au-dessus de la borne : u32::MAX + 1 retombe aussi sur None.
        assert_eq!(parse_content_range_total("offres 0-149/4294967296"), None);
        // Borne haute exacte : u32::MAX reste accepte (aucun off-by-one cote borne).
        assert_eq!(
            parse_content_range_total("offres 0-149/4294967295"),
            Some(u32::MAX)
        );
    }

    #[test]
    fn parse_content_range_total_refuse_un_total_negatif() {
        // Un total signe negatif n'a pas de sens et le parse u32 le rejette proprement.
        assert_eq!(parse_content_range_total("offres 0-149/-5"), None);
    }

    #[test]
    fn parse_content_range_total_tolere_les_espaces_autour_du_nombre() {
        // La fonction applique trim() apres le dernier '/', donc les espaces de
        // tete et de fin autour du nombre sont absorbes. Test qui acte ce comportement reel.
        assert_eq!(
            parse_content_range_total("offres 0-149/ 300749"),
            Some(300749)
        );
        assert_eq!(
            parse_content_range_total("offres 0-149/300749 "),
            Some(300749)
        );
    }

    #[test]
    fn parse_content_range_total_multi_slash_prend_le_dernier_segment() {
        // Comportement observe et deterministe : rsplit('/').next() prend le segment
        // APRES le dernier '/'. Donc un '/' supplementaire en fin de header change le
        // segment analyse. Ces tests documentent ce comportement reel, sans panic.

        // Un segment final non numerique (apres un '/' parasite) retombe sur None.
        assert_eq!(parse_content_range_total("offres 0-149/300749/extra"), None);
        // Si le dernier segment est numerique, c'est lui qui est lu (et non un autre nombre).
        assert_eq!(parse_content_range_total("items/12/34"), Some(34));
        // Header reduit a "/42" : le segment final "42" est lu sans panic.
        assert_eq!(parse_content_range_total("/42"), Some(42));
    }

    // --- Desérialisation defensive des offres (T-07-04) ---

    #[test]
    fn offers_response_deserialise_une_reponse_complete() {
        let json = r#"{
            "resultats": [
                {
                    "intitule": "Data Scientist H/F",
                    "description": "Au sein de l equipe data ...",
                    "entreprise": { "nom": "ACME", "siret": "12345678900012" }
                }
            ]
        }"#;
        let resp: OffersResponse =
            serde_json::from_str(json).expect("la reponse complete doit se desérialiser");
        let offers = resp.resultats.expect("resultats doit etre present");
        assert_eq!(offers.len(), 1);
        let offer = &offers[0];
        assert_eq!(offer.intitule.as_deref(), Some("Data Scientist H/F"));
        let entreprise = offer.entreprise.as_ref().expect("entreprise presente");
        assert_eq!(entreprise.nom.as_deref(), Some("ACME"));
        assert_eq!(entreprise.siret.as_deref(), Some("12345678900012"));
    }

    #[test]
    fn offers_response_tolere_les_champs_absents() {
        // Offre vide et offre sans bloc entreprise : aucun champ suppose present.
        let json = r#"{"resultats":[{}]}"#;
        let resp: OffersResponse =
            serde_json::from_str(json).expect("une offre sans champs doit se desérialiser");
        let offers = resp.resultats.expect("resultats present");
        assert_eq!(offers.len(), 1);
        assert!(offers[0].intitule.is_none());
        assert!(offers[0].description.is_none());
        assert!(offers[0].entreprise.is_none());
    }

    #[test]
    fn offers_response_sans_cle_resultats_est_geree() {
        // Corps inattendu sans la cle "resultats" : pas de panic, resultats == None.
        let resp: OffersResponse =
            serde_json::from_str("{}").expect("un corps sans resultats doit se desérialiser");
        assert!(resp.resultats.is_none());
    }

    #[test]
    fn offer_entreprise_presente_mais_siret_et_nom_absents() {
        // Cas frequent cote API : le bloc entreprise existe mais est vide.
        // Le bloc doit etre Some (present), ses champs internes None, sans panic.
        let json = r#"{"resultats":[{"entreprise":{}}]}"#;
        let resp: OffersResponse =
            serde_json::from_str(json).expect("une entreprise vide doit se desérialiser");
        let offers = resp.resultats.expect("resultats present");
        assert_eq!(offers.len(), 1);
        let entreprise = offers[0]
            .entreprise
            .as_ref()
            .expect("le bloc entreprise present doit etre Some, meme vide");
        assert!(
            entreprise.nom.is_none(),
            "nom absent doit donner None, pas une panic"
        );
        assert!(
            entreprise.siret.is_none(),
            "siret absent doit donner None, pas une panic"
        );
    }

    #[test]
    fn offer_entreprise_explicitement_null_est_geree() {
        // entreprise: null distinct d'un bloc vide : le champ optionnel doit etre None.
        let json = r#"{"resultats":[{"entreprise":null}]}"#;
        let resp: OffersResponse =
            serde_json::from_str(json).expect("entreprise null doit se desérialiser");
        let offers = resp.resultats.expect("resultats present");
        assert!(offers[0].entreprise.is_none());
    }

    #[test]
    fn offer_avec_champ_de_type_inattendu_echoue_proprement() {
        // intitule attendu en chaine : un nombre est un type incompatible.
        // serde doit refuser proprement (Err), jamais paniquer ni tronquer.
        let json = r#"{"resultats":[{"intitule":42}]}"#;
        let result: Result<OffersResponse, _> = serde_json::from_str(json);
        assert!(
            result.is_err(),
            "un intitule de type non chaine doit etre rejete par serde, sans panic"
        );
    }

    #[test]
    fn offer_avec_entreprise_de_type_inattendu_echoue_proprement() {
        // entreprise attendu en objet : une chaine est un type incompatible.
        let json = r#"{"resultats":[{"entreprise":"ACME"}]}"#;
        let result: Result<OffersResponse, _> = serde_json::from_str(json);
        assert!(
            result.is_err(),
            "un bloc entreprise de type non objet doit etre rejete par serde, sans panic"
        );
    }

    // --- Normalisation des noms (T-07-05) ---

    /// Helper de test : fabrique une offre avec nom et siret optionnels.
    fn offer_with(nom: Option<&str>, siret: Option<&str>) -> Offer {
        Offer {
            intitule: None,
            description: None,
            entreprise: Some(OfferEntreprise {
                nom: nom.map(|s| s.to_string()),
                siret: siret.map(|s| s.to_string()),
            }),
        }
    }

    #[test]
    fn normalize_name_ignore_la_forme_juridique_et_la_casse() {
        // "Lunatech SAS" et "LUNATECH" doivent converger vers la meme valeur.
        assert_eq!(normalize_name("Lunatech SAS"), normalize_name("LUNATECH"));
        assert_eq!(normalize_name("Lunatech SAS"), "lunatech");
    }

    #[test]
    fn normalize_name_retire_les_accents() {
        assert_eq!(normalize_name("Crédit Agricole"), "credit agricole");
    }

    #[test]
    fn normalize_name_retire_sa_en_mot_entier_sans_amputer_salon() {
        // "SA" en fin de raison sociale est retiree...
        assert_eq!(normalize_name("Boulangerie SA"), "boulangerie");
        // ...mais "Salon" ne doit jamais etre ampute en "lon".
        assert_eq!(normalize_name("Salon de coiffure"), "salon de coiffure");
    }

    #[test]
    fn normalize_name_normalise_les_espaces_et_la_ponctuation() {
        assert_eq!(normalize_name("  Foo,  Bar.  Baz  "), "foo bar baz");
    }

    // --- Normalisation : cas adverses (T-07-05, renfort) ---

    #[test]
    fn normalize_name_forme_juridique_seule_donne_vide() {
        // Une raison sociale reduite a une seule forme juridique n'a plus aucun
        // token apres filtrage. Comportement reel acte : chaine vide, sans panic.
        // Consequence metier a noter : deux entreprises nommees "SAS" et "SA" se
        // normalisent toutes deux en "" et seraient donc rattachables par nom.
        assert_eq!(normalize_name("SAS"), "");
        assert_eq!(normalize_name("SA"), "");
        assert_eq!(normalize_name("EURL"), "");
    }

    #[test]
    fn normalize_name_forme_juridique_au_debut_ou_milieu_est_retiree_comme_token() {
        // La forme juridique est retiree quelle que soit sa position (token par
        // token), le reste de la raison sociale est integralement preserve.
        assert_eq!(
            normalize_name("SARL Boulangerie Martin"),
            "boulangerie martin"
        );
        assert_eq!(
            normalize_name("Boulangerie SARL Martin"),
            "boulangerie martin"
        );
        assert_eq!(normalize_name("SAS Lunatech"), "lunatech");
    }

    #[test]
    fn normalize_name_chaine_vide_et_ponctuation_pure_donnent_vide() {
        // Aucun token alphanumerique : resultat vide, jamais de panic.
        assert_eq!(normalize_name(""), "");
        assert_eq!(normalize_name("---"), "");
        assert_eq!(normalize_name("!!!"), "");
        assert_eq!(normalize_name("   "), "");
    }

    #[test]
    fn normalize_name_accents_en_majuscules_sont_geres() {
        // Les accents en majuscules passent d'abord par to_lowercase (E majuscule
        // accentue devient minuscule accentue), puis la table d'accents les retire.
        // Comportement reel observe et acte : "ELECTRICITE" accentue en majuscules
        // converge vers "electricite" sans accent.
        assert_eq!(normalize_name("ÉLECTRICITÉ"), "electricite");
        assert_eq!(normalize_name("CRÉDIT AGRICOLE"), "credit agricole");
        // Et la convergence majuscule accentue / minuscule sans accent tient.
        assert_eq!(normalize_name("ÉLECTRICITÉ"), normalize_name("electricite"));
    }

    #[test]
    fn normalize_name_forme_juridique_et_casse_convergent() {
        // Deux raisons sociales ne differant que par la forme juridique et la casse
        // se normalisent a l'identique, donc deviennent rattachables par nom faible.
        assert_eq!(
            normalize_name("Crédit Agricole SA"),
            normalize_name("credit agricole")
        );
        assert_eq!(normalize_name("Crédit Agricole SA"), "credit agricole");
    }

    // --- Rattachement a l'entreprise (T-07-05) ---

    #[test]
    fn match_confidence_as_str_rend_les_valeurs_stables() {
        assert_eq!(MatchConfidence::Siret.as_str(), "siret");
        assert_eq!(MatchConfidence::Name.as_str(), "name");
    }

    #[test]
    fn attach_match_fort_par_siret() {
        // siret "12345678900012", siren "123456789" -> rattache, confiance Siret.
        let offers = vec![offer_with(Some("Autre Nom"), Some("12345678900012"))];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert_eq!(matched.len(), 1);
        assert_eq!(confidence, Some(MatchConfidence::Siret));
    }

    #[test]
    fn attach_match_faible_par_nom_si_siret_differe() {
        // SIRET non concordant mais nom normalise identique -> confiance Name.
        let offers = vec![offer_with(Some("Lunatech SAS"), Some("99999999900012"))];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert_eq!(matched.len(), 1);
        assert_eq!(confidence, Some(MatchConfidence::Name));
    }

    #[test]
    fn attach_match_faible_par_nom_si_siret_absent() {
        let offers = vec![offer_with(Some("Lunatech"), None)];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech SAS");
        assert_eq!(matched.len(), 1);
        assert_eq!(confidence, Some(MatchConfidence::Name));
    }

    #[test]
    fn attach_nom_cible_vide_ne_cree_pas_de_faux_rattachement() {
        // Nom cible reduit a une forme juridique -> normalise vide. Une offre
        // dont le nom se normalise aussi en vide ne doit PAS etre rattachee par
        // nom (pas de SIRET ici), sinon on inventerait un signal.
        let offers = vec![offer_with(Some("SARL"), None)];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "SAS");
        assert!(
            matched.is_empty(),
            "un nom cible vide ne doit rattacher aucune offre par nom"
        );
        assert_eq!(confidence, None);
    }

    #[test]
    fn attach_offre_non_concordante_est_ignoree() {
        // Ni siret ni nom ne concordent : offre ecartee, aucune confiance.
        let offers = vec![offer_with(Some("Autre Entreprise"), Some("99999999900012"))];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert!(matched.is_empty());
        assert_eq!(confidence, None);
    }

    #[test]
    fn attach_siret_plus_court_que_neuf_ne_panique_pas() {
        // get(..9) sur un siret trop court rend None : pas de match fort, pas de panic.
        let offers = vec![offer_with(Some("Lunatech"), Some("12345"))];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        // Le match fort echoue mais le nom rattache l'offre en faible.
        assert_eq!(matched.len(), 1);
        assert_eq!(confidence, Some(MatchConfidence::Name));
    }

    #[test]
    fn attach_entreprise_nom_et_siret_absents_sont_geres() {
        let offers = vec![
            Offer {
                intitule: None,
                description: None,
                entreprise: None,
            },
            offer_with(None, None),
        ];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert!(matched.is_empty());
        assert_eq!(confidence, None);
    }

    #[test]
    fn attach_liste_vide_rend_aucun_match() {
        let offers: Vec<Offer> = Vec::new();
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert!(matched.is_empty());
        assert_eq!(confidence, None);
    }

    // --- Rattachement : cas adverses sur la borne SIRET (T-07-05, renfort) ---

    #[test]
    fn attach_siren_off_by_one_n_est_pas_rattache() {
        // Le siret porte "123456789..." mais on cherche le siren "123456780"
        // (dernier chiffre du prefixe different). Le prefixe sur 9 caracteres
        // differe, donc pas de match fort. Le nom differe aussi, donc pas de match
        // faible. L'offre est ecartee, aucune confiance.
        let offers = vec![offer_with(Some("Autre Entreprise"), Some("12345678900012"))];
        let (matched, confidence) = attach_to_company(&offers, "123456780", "Lunatech");
        assert!(
            matched.is_empty(),
            "un siren differant d'un chiffre ne doit pas rattacher l'offre"
        );
        assert_eq!(confidence, None);
    }

    #[test]
    fn attach_siret_de_neuf_caracteres_egal_au_siren_match_fort() {
        // Borne exacte de get(..9) : un siret de tout juste 9 caracteres egal au
        // siren doit produire un match fort (pas d'off-by-one sur la borne haute).
        let offers = vec![offer_with(Some("Peu importe"), Some("123456789"))];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert_eq!(matched.len(), 1);
        assert_eq!(confidence, Some(MatchConfidence::Siret));
    }

    #[test]
    fn attach_siret_alphanumerique_compare_sur_les_neuf_premiers_caracteres() {
        // Comportement reel acte : la comparaison porte sur les 9 PREMIERS
        // caracteres du siret, sans validation numerique. Un siret dont les 9
        // premiers caracteres egalent le siren matche, meme s'il contient ensuite
        // des caracteres non numeriques. C'est un point a arbitrer cote produit
        // (le SIRET reel est purement numerique), documente ici sans correction prod.
        let offers = vec![offer_with(Some("Peu importe"), Some("123456789AB12"))];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert_eq!(matched.len(), 1);
        assert_eq!(confidence, Some(MatchConfidence::Siret));
    }

    #[test]
    fn attach_melange_siret_nom_et_rien_confiance_globale_siret() {
        // Trois offres : une matche par SIRET, une par nom, une ne matche pas.
        // Strategie documentee (plan, "Flux principal") : toutes les offres
        // rattachees (fort OU faible) sont retenues, la confiance globale est Siret
        // des qu'au moins un match fort existe. On verifie ce que la fonction
        // retient reellement : 2 offres retenues, l'intrus ecarte, confiance Siret.
        let offers = vec![
            offer_with(Some("Peu importe"), Some("12345678900012")), // SIRET fort
            offer_with(Some("Lunatech"), Some("99999999900012")),    // nom faible
            offer_with(Some("Inconnue"), Some("88888888800000")),    // rien
        ];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert_eq!(
            matched.len(),
            2,
            "les matchs fort et faible sont retenus, l'intrus est ecarte"
        );
        assert_eq!(confidence, Some(MatchConfidence::Siret));
    }

    #[test]
    fn attach_un_match_fort_prime_sur_les_matchs_faibles() {
        // Une offre par nom (faible) + une offre par SIRET (fort) : confiance globale Siret.
        let offers = vec![
            offer_with(Some("Lunatech"), None),
            offer_with(Some("Peu importe"), Some("12345678900012")),
        ];
        let (matched, confidence) = attach_to_company(&offers, "123456789", "Lunatech");
        assert_eq!(matched.len(), 2);
        assert_eq!(confidence, Some(MatchConfidence::Siret));
    }

    // --- Derivation des signaux (T-07-06) ---

    /// Helper de test : fabrique une offre avec intitule et description optionnels.
    fn offer_text(intitule: Option<&str>, description: Option<&str>) -> Offer {
        Offer {
            intitule: intitule.map(|s| s.to_string()),
            description: description.map(|s| s.to_string()),
            entreprise: None,
        }
    }

    #[test]
    fn derive_signals_compte_les_offres_ai_et_le_volume_rattache() {
        // Trois offres rattachees : deux orientees AI ("data scientist", "machine
        // learning"/"llm"), une sans aucun mot-cle. matched_offers = taille du jeu.
        let o1 = offer_text(Some("Data Scientist"), Some("equipe data"));
        let o2 = offer_text(
            Some("Ingenieur"),
            Some("machine learning et llm en production"),
        );
        let o3 = offer_text(Some("Comptable"), Some("tenue des comptes"));
        let matched: Vec<&Offer> = vec![&o1, &o2, &o3];

        let (matched_offers, ai_offers_count, _data, _kw) = derive_signals(&matched);

        assert_eq!(matched_offers, 3);
        assert_eq!(ai_offers_count, 2);
    }

    #[test]
    fn derive_signals_keywords_found_est_deduplique_et_complet() {
        // Deux offres mentionnant "machine learning" : le mot-cle n'apparait qu'une
        // fois. Plusieurs mots-cles distincts sont tous listes.
        let o1 = offer_text(Some("ML"), Some("machine learning avec du nlp"));
        let o2 = offer_text(Some("ML bis"), Some("encore du machine learning et du llm"));
        let matched: Vec<&Offer> = vec![&o1, &o2];

        let (_m, _ai, _data, keywords_found) = derive_signals(&matched);

        // Pas de doublon de "machine learning".
        assert_eq!(
            keywords_found
                .iter()
                .filter(|k| k.as_str() == "machine learning")
                .count(),
            1
        );
        // Tous les mots-cles distincts sont presents.
        assert!(keywords_found.contains(&"machine learning".to_string()));
        assert!(keywords_found.contains(&"nlp".to_string()));
        assert!(keywords_found.contains(&"llm".to_string()));
        // Ordre stable : ordre d'apparition dans AI_KEYWORDS (machine learning avant nlp/llm).
        let pos_ml = keywords_found
            .iter()
            .position(|k| k == "machine learning")
            .unwrap();
        let pos_nlp = keywords_found.iter().position(|k| k == "nlp").unwrap();
        assert!(pos_ml < pos_nlp);
    }

    #[test]
    fn derive_signals_offre_sans_intitule_ni_description_ne_compte_pas() {
        // Champs None : texte vide, aucune categorie, aucune panic.
        let o1 = offer_text(None, None);
        let matched: Vec<&Offer> = vec![&o1];

        let (matched_offers, ai_offers_count, data_offers_count, keywords_found) =
            derive_signals(&matched);

        assert_eq!(matched_offers, 1);
        assert_eq!(ai_offers_count, 0);
        assert_eq!(data_offers_count, 0);
        assert!(keywords_found.is_empty());
    }

    #[test]
    fn derive_signals_data_et_ai_se_recouvrent_selon_les_mots_cles() {
        // "data scientist" compte en data ET en AI (mot-cle commun aux deux listes).
        // "ml engineer" compte en AI mais pas en data (aucun terme data-centrique).
        let data_sci = offer_text(Some("Data Scientist"), Some("modeles predictifs"));
        let ml_eng = offer_text(Some("ML Engineer"), Some("mise en production de modeles"));
        let matched: Vec<&Offer> = vec![&data_sci, &ml_eng];

        let (matched_offers, ai_offers_count, data_offers_count, _kw) = derive_signals(&matched);

        assert_eq!(matched_offers, 2);
        assert_eq!(ai_offers_count, 2);
        // Seule l'offre data scientist est data-centrique.
        assert_eq!(data_offers_count, 1);
        // Coherence documentee : data_offers_count <= matched_offers.
        assert!(data_offers_count <= matched_offers);
    }

    #[test]
    fn derive_signals_liste_vide_rend_tout_a_zero() {
        let matched: Vec<&Offer> = Vec::new();
        let (matched_offers, ai_offers_count, data_offers_count, keywords_found) =
            derive_signals(&matched);

        assert_eq!(matched_offers, 0);
        assert_eq!(ai_offers_count, 0);
        assert_eq!(data_offers_count, 0);
        assert_eq!(keywords_found, Vec::<String>::new());
    }

    // --- Derivation des signaux : sous-chaines, casse, accents (T-07-06, renfort) ---

    #[test]
    fn derive_signals_data_sur_mot_contenant_data_n_est_plus_compte() {
        // Correctif applique : le matching porte desormais sur des MOTS ENTIERS, donc
        // "data" ne matche plus en sous-chaine de "mandataire" (man-DATA-ire). Une
        // offre de mandataire immobilier, sans vrai terme data ni AI, n'est donc plus
        // comptee data : plus de faux positif (la spec proscrit tout signal invente).
        let o1 = offer_text(
            Some("Mandataire immobilier"),
            Some("Vous gerez un portefeuille de biens, aucune competence technique requise"),
        );
        let matched: Vec<&Offer> = vec![&o1];

        let (matched_offers, ai_offers_count, data_offers_count, _kw) = derive_signals(&matched);

        assert_eq!(matched_offers, 1);
        // Aucun vrai terme AI : pas de faux positif cote AI.
        assert_eq!(ai_offers_count, 0);
        // Plus de faux positif : "data" n'est pas un mot entier de "mandataire".
        assert_eq!(
            data_offers_count, 0,
            "'data' en sous-chaine de 'mandataire' ne doit plus compter (matching par mots entiers)"
        );
    }

    #[test]
    fn derive_signals_texte_neutre_sans_sous_chaine_data_n_est_pas_compte() {
        // Contre-point du test precedent : une offre tout aussi neutre mais dont
        // AUCUN mot ne contient la sous-chaine "data" n'est PAS comptee en data.
        // Cela isole la cause du faux positif (la sous-chaine, pas le caractere
        // "neutre" de l'offre) et garantit que le matching n'est pas globalement casse.
        let o1 = offer_text(
            Some("Candidature spontanee comptabilite"),
            Some("Tenue des comptes, sans aucune mission technique"),
        );
        let matched: Vec<&Offer> = vec![&o1];

        let (_m, ai_offers_count, data_offers_count, keywords_found) = derive_signals(&matched);

        assert_eq!(ai_offers_count, 0);
        assert_eq!(
            data_offers_count, 0,
            "aucune sous-chaine data/donnees ici : l'offre ne doit pas etre data"
        );
        assert!(keywords_found.is_empty());
    }

    #[test]
    fn derive_signals_ai_rag_en_sous_chaine_n_est_plus_compte() {
        // Correctif applique : "rag" (Retrieval Augmented Generation) n'est plus
        // matche en sous-chaine de mots FR courants (ga-RAG-e, o-RAG-e, f-RAG-ile).
        // Une offre de garagiste, sans aucun lien avec l'AI, n'est donc plus comptee
        // AI et "rag" ne remonte plus dans keywords_found : plus de signal Talent gonfle.
        let o1 = offer_text(
            Some("Mecanicien garage automobile"),
            Some("Entretien de vehicules, travail fragile par temps d orage"),
        );
        let matched: Vec<&Offer> = vec![&o1];

        let (matched_offers, ai_offers_count, _data, keywords_found) = derive_signals(&matched);

        assert_eq!(matched_offers, 1);
        // Plus de faux positif : "rag" n'est un mot entier ni de garage, ni d'orage, ni de fragile.
        assert_eq!(
            ai_offers_count, 0,
            "'rag' en sous-chaine ne doit plus compter AI (matching par mots entiers)"
        );
        assert!(
            !keywords_found.contains(&"rag".to_string()),
            "le faux positif 'rag' ne doit plus remonter dans keywords_found"
        );
        assert!(keywords_found.is_empty());
    }

    #[test]
    fn derive_signals_accents_sur_donnees_sont_desormais_comptes() {
        // Correctif applique : le texte d'analyse est desormais desaccentue (meme
        // table que normalize_name) avant le matching. Une offre ecrite "données"
        // avec accent est donc reconnue par le mot-cle "donnees" sans accent, comme
        // sa variante sans accent : le faux negatif est corrige.
        let accentue = offer_text(
            Some("Ingénieur données"),
            Some("traitement de données métier"),
        );
        let sans_accent = offer_text(
            Some("Ingenieur donnees"),
            Some("traitement de donnees metier"),
        );

        let (_m1, _ai1, data_accentue, _kw1) = derive_signals(&[&accentue]);
        let (_m2, _ai2, data_sans_accent, _kw2) = derive_signals(&[&sans_accent]);

        // L'accent ne fait plus echouer le match : "données" est compte data.
        assert_eq!(
            data_accentue, 1,
            "'données' accentue doit etre reconnu apres desaccentuation du texte d'analyse"
        );
        // La variante sans accent reste comptee : les deux convergent desormais.
        assert_eq!(
            data_sans_accent, 1,
            "la variante sans accent reste comptee data, comme la variante accentuee"
        );
    }

    #[test]
    fn derive_signals_garde_fou_mots_entiers_et_accents() {
        // Garde-fou explicite du correctif T-07-06 (matching par mots entiers +
        // desaccentuation), regroupant les quatre cas critiques :
        // - "garage" ne doit pas compter AI (pas de "rag" en sous-chaine),
        // - "mandataire" ne doit pas compter data (pas de "data" en sous-chaine),
        // - "Data Scientist" doit bien compter data ET AI (mot entier / sequence),
        // - "Ingenieur données" accentue doit bien compter data (desaccentuation).
        let garage = offer_text(Some("Garagiste"), Some("travail au garage"));
        let mandataire = offer_text(Some("Mandataire"), Some("gestion de mandats"));
        let data_sci = offer_text(Some("Data Scientist"), None);
        let donnees = offer_text(Some("Ingénieur données"), None);

        let (_m1, ai_garage, data_garage, kw_garage) = derive_signals(&[&garage]);
        assert_eq!(ai_garage, 0, "'garage' ne doit pas compter AI");
        assert_eq!(data_garage, 0);
        assert!(kw_garage.is_empty());

        let (_m2, ai_mandataire, data_mandataire, _kw2) = derive_signals(&[&mandataire]);
        assert_eq!(ai_mandataire, 0);
        assert_eq!(data_mandataire, 0, "'mandataire' ne doit pas compter data");

        let (_m3, ai_data_sci, data_data_sci, kw_data_sci) = derive_signals(&[&data_sci]);
        assert_eq!(ai_data_sci, 1, "'data scientist' doit compter AI");
        assert_eq!(data_data_sci, 1, "'data scientist' doit compter data");
        assert!(kw_data_sci.contains(&"data scientist".to_string()));

        let (_m4, _ai4, data_donnees, _kw4) = derive_signals(&[&donnees]);
        assert_eq!(
            data_donnees, 1,
            "'données' accentue doit compter data apres desaccentuation"
        );
    }

    #[test]
    fn derive_signals_casse_majuscule_dans_intitule_est_comptee() {
        // Comportement attendu et confirme : le texte passe par to_lowercase avant
        // match, donc un intitule en casse mixte "Data Scientist" est bien reconnu
        // (data ET ai), sans dependre de la casse de l'entree.
        let o1 = offer_text(Some("DATA SCIENTIST H/F"), None);
        let matched: Vec<&Offer> = vec![&o1];

        let (_m, ai_offers_count, data_offers_count, keywords_found) = derive_signals(&matched);

        assert_eq!(ai_offers_count, 1);
        assert_eq!(data_offers_count, 1);
        assert!(keywords_found.contains(&"data scientist".to_string()));
    }

    #[test]
    fn derive_signals_mot_cle_uniquement_dans_intitule_compte() {
        // Le texte d'analyse est intitule + " " + description. Un mot-cle present
        // uniquement dans l'intitule (description None) doit compter.
        let o1 = offer_text(Some("Machine Learning Engineer"), None);
        let matched: Vec<&Offer> = vec![&o1];

        let (_m, ai_offers_count, _data, keywords_found) = derive_signals(&matched);

        assert_eq!(ai_offers_count, 1);
        assert!(keywords_found.contains(&"machine learning".to_string()));
    }

    #[test]
    fn derive_signals_mot_cle_uniquement_dans_description_compte() {
        // Symetrique : intitule None, mot-cle present uniquement dans la description.
        let o1 = offer_text(
            None,
            Some("Vous travaillerez sur des projets de deep learning"),
        );
        let matched: Vec<&Offer> = vec![&o1];

        let (_m, ai_offers_count, _data, keywords_found) = derive_signals(&matched);

        assert_eq!(ai_offers_count, 1);
        assert!(keywords_found.contains(&"deep learning".to_string()));
    }

    #[test]
    fn derive_signals_keywords_found_ordre_stable_quel_que_soit_l_ordre_des_offres() {
        // Invariant d'ordre : keywords_found suit l'ordre d'AI_KEYWORDS, pas l'ordre
        // d'apparition dans les offres. On insere volontairement les mots-cles dans
        // un ordre INVERSE de AI_KEYWORDS a travers deux offres, et on verifie que la
        // sortie reste triee selon AI_KEYWORDS, sans doublon.
        // Ordre dans AI_KEYWORDS : machine learning(0) < llm(6) < nlp(10) < computer vision(11).
        let o1 = offer_text(Some("computer vision et nlp"), None);
        let o2 = offer_text(Some("llm et machine learning"), None);
        let matched: Vec<&Offer> = vec![&o1, &o2];

        let (_m, _ai, _data, keywords_found) = derive_signals(&matched);

        // Ordre attendu = ordre d'AI_KEYWORDS, peu importe l'ordre d'insertion.
        assert_eq!(
            keywords_found,
            vec![
                "machine learning".to_string(),
                "llm".to_string(),
                "nlp".to_string(),
                "computer vision".to_string(),
            ]
        );
        // Determinisme : un second appel sur le meme jeu rend la meme sortie.
        let (_m2, _ai2, _data2, keywords_found_bis) = derive_signals(&matched);
        assert_eq!(keywords_found, keywords_found_bis);
    }

    // --- Integration HTTP mockee de offers_for (T-07-09) ---
    //
    // Ces tests montent un MockServer wiremock local qui sert a la fois le chemin
    // OAuth (`/connexion/oauth2/access_token`) et le chemin de recherche
    // (`/partenaire/offresdemploi/v2/offres/search`) : aucun appel reseau reel.
    // Le `config_test()` est surcharge pour pointer auth ET data sur le mock, et
    // pour fournir des credentials non vides (sinon offers_for court-circuite en
    // NotQueried avant tout appel). Le cache de jeton part vide a chaque test.
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Config de test pointee sur un MockServer, avec credentials presents.
    ///
    /// auth et data partagent la meme base (les chemins different) pour qu'un
    /// seul MockServer serve les deux endpoints.
    fn config_pointing_at(mock_uri: &str) -> AppConfig {
        let mut config = config_test();
        config.france_travail_auth_base = mock_uri.to_string();
        config.france_travail_base = mock_uri.to_string();
        config.france_travail_client_id = Some("id".into());
        config.france_travail_client_secret = Some("secret".into());
        config
    }

    /// Cache de jeton vide, force le passage par le fetch OAuth mocke.
    fn empty_cache() -> SharedTokenCache {
        Arc::new(RwLock::new(None))
    }

    /// Monte la reponse OAuth nominale (200, jeton valide) sur le MockServer.
    async fn mount_token_ok(server: &MockServer) {
        Mock::given(method("POST"))
            .and(path("/connexion/oauth2/access_token"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"access_token":"tok","expires_in":1499})),
            )
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn offers_for_matched_par_siret_avec_offre_ai() {
        // Token 200 puis search 200 avec une offre dont le siret porte le siren
        // teste et dont l'intitule est oriente AI : on attend un rattachement fort
        // (confiance "siret"), au moins une offre rattachee et au moins une offre AI.
        let server = MockServer::start().await;
        mount_token_ok(&server).await;

        Mock::given(method("GET"))
            .and(path("/partenaire/offresdemploi/v2/offres/search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "resultats": [
                    {
                        "intitule": "Data Scientist H/F",
                        "description": "machine learning au sein de l equipe data",
                        "entreprise": { "nom": "Lunatech", "siret": "12345678900012" }
                    }
                ]
            })))
            .mount(&server)
            .await;

        let config = config_pointing_at(&server.uri());
        let cache = empty_cache();
        let http = reqwest::Client::new();

        let signals = offers_for(&http, &config, &cache, "Lunatech", "123456789")
            .await
            .expect("le flux nominal Matched doit reussir");

        assert_eq!(signals.outcome, FranceTravailOutcome::Matched);
        assert!(signals.matched_offers >= 1);
        assert!(signals.ai_offers_count >= 1);
        assert_eq!(signals.match_confidence.as_deref(), Some("siret"));
    }

    #[tokio::test]
    async fn offers_for_no_match_quand_aucune_offre_ne_correspond() {
        // Token 200 puis search 200 avec une offre dont NI le siret NI le nom ne
        // correspondent a l'entreprise auditee : interroge mais sans rattachement.
        let server = MockServer::start().await;
        mount_token_ok(&server).await;

        Mock::given(method("GET"))
            .and(path("/partenaire/offresdemploi/v2/offres/search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "resultats": [
                    {
                        "intitule": "Comptable",
                        "description": "tenue des comptes",
                        "entreprise": { "nom": "Autre Entreprise", "siret": "99999999900012" }
                    }
                ]
            })))
            .mount(&server)
            .await;

        let config = config_pointing_at(&server.uri());
        let cache = empty_cache();
        let http = reqwest::Client::new();

        let signals = offers_for(&http, &config, &cache, "Lunatech", "123456789")
            .await
            .expect("une recherche sans rattachement doit reussir en NoMatch");

        assert_eq!(signals.outcome, FranceTravailOutcome::NoMatch);
        assert_eq!(signals.matched_offers, 0);
        assert!(signals.match_confidence.is_none());
    }

    #[tokio::test]
    async fn offers_for_traite_le_statut_206_comme_un_succes() {
        // Token 200 puis search 206 (Partial Content) avec un header Content-Range.
        // Le 206 est un succes (pagination), et total_offers est lu dans le header
        // (300749), pas deduit de la taille de la liste (ici une seule offre).
        let server = MockServer::start().await;
        mount_token_ok(&server).await;

        Mock::given(method("GET"))
            .and(path("/partenaire/offresdemploi/v2/offres/search"))
            .respond_with(
                ResponseTemplate::new(206)
                    .insert_header("Content-Range", "offres 0-149/300749")
                    .set_body_json(serde_json::json!({
                        "resultats": [
                            {
                                "intitule": "Machine Learning Engineer",
                                "description": "mise en production de modeles",
                                "entreprise": { "nom": "Lunatech", "siret": "12345678900012" }
                            }
                        ]
                    })),
            )
            .mount(&server)
            .await;

        let config = config_pointing_at(&server.uri());
        let cache = empty_cache();
        let http = reqwest::Client::new();

        let signals = offers_for(&http, &config, &cache, "Lunatech", "123456789")
            .await
            .expect("un statut 206 doit etre traite comme un succes");

        assert_eq!(signals.outcome, FranceTravailOutcome::Matched);
        // Le total provient du header Content-Range, pas de la taille de la liste.
        assert_eq!(signals.total_offers, 300749);
        assert!(signals.matched_offers >= 1);
    }

    #[tokio::test]
    async fn offers_for_degrade_gracieusement_sur_400_invalid_client() {
        // Le token renvoie 400 invalid_client (credentials erronas). offers_for doit
        // renvoyer Err (sans paniquer) : cette erreur est neutralisee en prod par le
        // `.ok()` de enrich.rs, donc l'audit n'est pas interrompu. Le secret n'est
        // jamais journalise (garanti par le code de prod, non asserte ici).
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/connexion/oauth2/access_token"))
            .respond_with(
                ResponseTemplate::new(400)
                    .set_body_json(serde_json::json!({"error":"invalid_client"})),
            )
            .mount(&server)
            .await;

        let config = config_pointing_at(&server.uri());
        let cache = empty_cache();
        let http = reqwest::Client::new();

        let result = offers_for(&http, &config, &cache, "Lunatech", "123456789").await;

        assert!(
            result.is_err(),
            "un 400 invalid_client sur le token doit remonter une erreur, neutralisee en prod"
        );
    }
}
