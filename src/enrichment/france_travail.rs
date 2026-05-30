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
#[allow(dead_code)] // cable par offers_for en T-07-07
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
#[allow(dead_code)] // cable par offers_for en T-07-07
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
#[allow(dead_code)] // cable par offers_for en T-07-07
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

pub async fn offers_for(
    http: &reqwest::Client,
    config: &AppConfig,
    siret_or_siren: &str,
) -> AppResult<FranceTravailSignals> {
    // V1 : sans OAuth, on retourne un stub à 0 si les credentials sont absents.
    // V1.1 : implémenter le flow OAuth2 client_credentials et requêter /offres/search.

    if config.france_travail_client_id.is_none() {
        return Ok(FranceTravailSignals::default());
    }

    // TODO : implémenter le flow OAuth + appel API. Squelette ci-dessous.
    let _ = (http, siret_or_siren);
    tracing::debug!("France Travail enrichment : OAuth flow non implémenté en V1");
    Ok(FranceTravailSignals::default())
}

#[allow(dead_code)]
fn count_ai_keywords(description: &str) -> usize {
    let lower = description.to_lowercase();
    AI_KEYWORDS.iter().filter(|k| lower.contains(*k)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Config minimale de test, surchargeable par le test appelant.
    fn config_test() -> AppConfig {
        AppConfig {
            host: "0.0.0.0".into(),
            port: 3000,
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
}
