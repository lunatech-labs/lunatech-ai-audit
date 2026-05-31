//! Questionnaire en 4 étapes (Confirm, Self-eval, Use case, Submit).
//!
//! GET  /audit/:id/step/:n  affiche l'étape
//! POST /audit/:id/step/:n  sauvegarde puis redirige vers step n+1 ou /result

use crate::{
    error::{AppError, AppResult},
    models::{assessment::Assessment, company_profile::CompanyProfile},
    AppState,
};
use askama::Template;
use askama_axum::IntoResponse;
use axum::extract::{Path, RawForm, State};
use axum::response::Redirect;
use axum::response::Response;
use serde_json::{Map, Value};

#[derive(Template)]
#[template(path = "questionnaire.html")]
pub struct StepTemplate {
    pub audit_id: String,
    pub step: u8,
    pub total_steps: u8,
    pub progress_pct: u8,
    pub company_name: String,
    pub primary_color: String,
    /// Profil entreprise consolide, renseigne uniquement a l'etape de
    /// confirmation (`step == 1`), sinon `None`. Alimente l'encart profil.
    pub profile: Option<CompanyProfile>,
    /// Login d'une organisation GitHub publique, signal secondaire de l'encart
    /// de confirmation. `None` hors confirmation ou si absent de l'enrichment.
    pub github_org: Option<String>,
    /// URL d'un site web detecte, signal secondaire de l'encart de
    /// confirmation. `None` hors confirmation ou si absent de l'enrichment.
    pub website_url: Option<String>,
    /// Option de la question de taille (`q1_size`) a pre-selectionner. `None`
    /// hors confirmation ou si la taille est inconnue (aucune pre-selection).
    pub prefilled_size: Option<String>,
}

/// Signaux secondaires propres a l'encart de confirmation, lus depuis le blob
/// enrichment. Volontairement hors de `CompanyProfile` (contrat partage avec le
/// rapport, borne aux faits entreprise communs). Faits en lecture seule, jamais
/// d'I/O.
struct QuestionnaireSignals {
    /// Login d'une organisation GitHub publique, `None` si absent.
    github_org: Option<String>,
    /// URL d'un site web detecte, `None` si absent.
    website_url: Option<String>,
}

/// Lit les deux signaux secondaires du questionnaire depuis le blob enrichment.
///
/// Lecture defensive en miroir de `company_profile::derive` : `Value::get` puis
/// `as_str`, jamais de `unwrap` ni de `from_value`. Cle absente, `null`, chaine
/// vide (apres trim) ou type inattendu retombe en `None`, sans panic. N'expose
/// que `github.org_login` et `website.url` : pas de langages, repos ou tech, qui
/// sont des signaux de scoring et non des faits a confirmer.
fn read_signals(enrichment: &Value) -> QuestionnaireSignals {
    QuestionnaireSignals {
        github_org: read_nested_str(enrichment, "github", "org_login"),
        website_url: read_nested_str(enrichment, "website", "url"),
    }
}

/// Lit une chaine non vide a `enrichment.<section>.<field>`, sinon `None`.
///
/// La valeur est nettoyee (`trim`) : une chaine vide apres trim retombe en
/// `None`. Toute structure inattendue (section scalaire, champ absent, type non
/// chaine, blob scalaire) retombe en `None` sans panic.
fn read_nested_str(enrichment: &Value, section: &str, field: &str) -> Option<String> {
    let raw = enrichment.get(section)?.get(field)?.as_str()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Convertit un code de tranche d'effectif INSEE simplifie en l'option de la
/// question de taille du formulaire (`q1_size`). `None` si inconnu, absent ou
/// vide (graceful degradation : aucune option pre-selectionnee).
///
/// Note sur l'ETI : la definition INSEE de l'entreprise de taille intermediaire
/// couvre 250 a 4999 salaries, ce qui chevauche deux options du formulaire
/// (`250-999` et `1000-4999`). Faute d'effectif precis dans le code de tranche
/// simplifie, on retient `250-999` comme defaut conservateur ; l'utilisateur
/// garde la main pour corriger.
fn size_bucket_to_option(bucket: &str) -> Option<&'static str> {
    match bucket {
        "TPE" => Some("<10"),
        "PE" => Some("10-49"),
        "ME" => Some("50-249"),
        // ETI : 250 a 4999 salaries (INSEE), palier bas conservateur.
        "ETI" => Some("250-999"),
        "GE" => Some("5000+"),
        _ => None,
    }
}

/// Resout le code de tranche d'effectif brut (TPE/PE/ME/ETI/GE) par la meme
/// cascade que `company_profile::derive` : colonne `assessment.size_bucket` en
/// priorite, puis `enrichment.sirene.size_bucket`, puis
/// `enrichment.company.size_bucket`.
///
/// Lecture defensive du blob, retombe en `None` si la taille est absente
/// partout. Retourne le CODE brut, pas le libelle lisible.
fn resolve_size_bucket(assessment: &Assessment) -> Option<String> {
    assessment
        .size_bucket
        .clone()
        .or_else(|| read_nested_str(&assessment.enrichment, "sirene", "size_bucket"))
        .or_else(|| read_nested_str(&assessment.enrichment, "company", "size_bucket"))
}

/// Assemble le template de l'ETAPE DE CONFIRMATION (`step == 1`) a partir d'un
/// `Assessment` deja charge.
///
/// Fonction pure et deterministe (aucun I/O, `current_year` injecte) pour rester
/// testable sans `State` ni horloge. Elle derive le profil entreprise via
/// [`company_profile::derive`], lit les signaux secondaires via [`read_signals`]
/// et pre-remplit la taille via [`resolve_size_bucket`] puis
/// [`size_bucket_to_option`]. Toutes ces lectures sont defensives : un
/// enrichment partiel ou vide produit un template construisible ou les champs
/// optionnels valent `None` (graceful degradation).
fn build_confirm_template(
    assessment: &Assessment,
    current_year: u16,
    primary_color: String,
) -> StepTemplate {
    // L'encart de confirmation du questionnaire est rendu en francais (UI FR).
    let profile =
        crate::models::company_profile::derive(assessment, current_year, crate::i18n::Locale::Fr);
    let signals = read_signals(&assessment.enrichment);
    let prefilled_size = resolve_size_bucket(assessment)
        .and_then(|bucket| size_bucket_to_option(&bucket))
        .map(String::from);

    StepTemplate {
        audit_id: assessment.id.clone(),
        step: 1,
        total_steps: 3,
        progress_pct: 100 / 3,
        company_name: assessment.company_name.clone(),
        primary_color,
        profile: Some(profile),
        github_org: signals.github_org,
        website_url: signals.website_url,
        prefilled_size,
    }
}

pub async fn show_step(
    State(state): State<AppState>,
    Path((id, n)): Path<(String, u8)>,
) -> AppResult<Response> {
    if !(1..=3).contains(&n) {
        return Err(AppError::NotFound);
    }

    // Audit introuvable -> NotFound, comme la requete partielle precedente
    // (Assessment::load propagerait sinon une erreur Database en 500).
    let assessment = Assessment::load(&state.db, &id)
        .await
        .map_err(|_| AppError::NotFound)?;

    let primary_color = state.config.company_primary_color.clone();

    let tpl = if n == 1 {
        // Annee courante derivee comme dans report/data.rs : year() renvoie un
        // i32, borne en u16 (derive traite proprement l'annee aberrante).
        let current_year = {
            use chrono::Datelike;
            chrono::Utc::now().year().clamp(0, u16::MAX as i32) as u16
        };
        build_confirm_template(&assessment, current_year, primary_color)
    } else {
        // Etapes 2 et 3 : pas d'encart profil, champs optionnels a None.
        StepTemplate {
            audit_id: assessment.id.clone(),
            step: n,
            total_steps: 3,
            progress_pct: (n as u32 * 100 / 3) as u8,
            company_name: assessment.company_name.clone(),
            primary_color,
            profile: None,
            github_org: None,
            website_url: None,
            prefilled_size: None,
        }
    };
    Ok(tpl.into_response())
}

/// Normalise un corps `application/x-www-form-urlencoded` en JSON typé.
///
/// Regle de typage generique (pas de liste de clés codée en dur) : c'est le
/// format de la valeur qui décide.
///
/// - une clé apparaissant plusieurs fois devient un tableau JSON de chaînes
///   (cas des cases à cocher comme `q6_stack`, `q8_governance`) ;
/// - une clé unique dont la valeur parse intégralement en entier devient un
///   nombre JSON (cas des sliders `q3` à `q10`) ;
/// - sinon la valeur reste une chaîne (texte libre `q12_usecase`, enums
///   `q13`/`q14`/`q15`, confirmation `q1_confirm`).
///
/// Ne panique jamais : sur corps vide ou illisible, renvoie un objet vide.
/// L'ordre des clés en sortie n'est pas significatif (le scoring lit chaque
/// réponse par clé, jamais par position).
pub fn parse_answers(raw: &[u8]) -> Value {
    // Regroupe les valeurs par clé : chaque clé accumule la liste de ses
    // occurrences (une seule pour un slider, plusieurs pour une case à cocher).
    let mut grouped: Map<String, Value> = Map::new();

    for (key, value) in form_urlencoded::parse(raw) {
        let key = key.into_owned();
        let value = Value::String(value.into_owned());
        match grouped.get_mut(&key) {
            Some(Value::Array(arr)) => arr.push(value),
            _ => {
                grouped.insert(key, Value::Array(vec![value]));
            }
        }
    }

    let mut out = Map::new();
    for (key, values) in grouped {
        let mut values = match values {
            Value::Array(arr) => arr,
            _ => continue,
        };
        let typed = if values.len() > 1 {
            // Clé répétée : tableau de chaînes, sans coercition numérique des éléments.
            Value::Array(values)
        } else {
            // Occurrence unique : coercition en entier si la valeur parse intégralement.
            let s = match values.pop() {
                Some(Value::String(s)) => s,
                _ => continue,
            };
            match s.parse::<i64>() {
                Ok(n) => Value::Number(n.into()),
                Err(_) => Value::String(s),
            }
        };
        out.insert(key, typed);
    }

    Value::Object(out)
}

/// Enregistre les reponses d'une etape et redirige vers la suivante.
///
/// Le corps urlencoded est normalise par [`parse_answers`] (sliders en nombres,
/// cases a cocher en tableaux), fusionne dans le JSON `answers` de l'audit, puis
/// persiste. Redirige vers l'etape n+1, ou vers `/result` apres l'etape 3.
/// Renvoie `NotFound` si l'audit n'existe pas.
pub async fn submit_step(
    State(state): State<AppState>,
    Path((id, n)): Path<(String, u8)>,
    // RawForm consomme le corps : il doit rester le DERNIER extracteur.
    RawForm(raw): RawForm,
) -> AppResult<Redirect> {
    let new_answers = parse_answers(raw.as_ref());

    // Merge des réponses dans le JSON 'answers' de l'audit.
    let existing: (Option<String>,) = sqlx::query_as("SELECT answers FROM assessment WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::NotFound)?;

    let mut current: Value = existing
        .0
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    if let (Some(cur), Some(new)) = (current.as_object_mut(), new_answers.as_object()) {
        for (k, v) in new {
            cur.insert(k.clone(), v.clone());
        }
    }

    sqlx::query("UPDATE assessment SET answers = ? WHERE id = ?")
        .bind(current.to_string())
        .bind(&id)
        .execute(&state.db)
        .await?;

    // Etape finale : on finalise l'audit (pose completed_at une seule fois) puis
    // on declenche l'envoi du lien de rapport en arriere-plan (fire and forget).
    if n == 3 {
        finalize_audit(&state, &id).await?;
    }

    let next = match n {
        1 | 2 => format!("/audit/{}/step/{}", id, n + 1),
        3 => format!("/audit/{}/result", id),
        _ => return Err(AppError::NotFound),
    };
    Ok(Redirect::to(&next))
}

/// Finalise l'audit a la derniere etape : pose `completed_at` et declenche
/// l'envoi du lien de rapport en arriere-plan (spec 03, T-03-24, AC 21).
///
/// `completed_at` est ecrit en ISO 8601 (RFC 3339) une seule fois, via un
/// `UPDATE ... WHERE completed_at IS NULL` : un re-POST de l'etape finale ne
/// l'ecrase pas, ce qui preserve l'idempotence du numero de reference LUNA et de
/// la date d'audit imprimee dans l'email comme dans un telechargement ulterieur.
///
/// L'envoi de l'email est `tokio::spawn`e (fire and forget) : un echec est trace
/// en `error!` sans jamais interrompre la reponse utilisateur (graceful
/// degradation). Le telechargement direct du PDF reste possible quoi qu'il
/// arrive.
async fn finalize_audit(state: &AppState, id: &str) -> AppResult<()> {
    // Idempotence : on ne (re)pose completed_at que s'il est encore NULL.
    let result =
        sqlx::query("UPDATE assessment SET completed_at = ? WHERE id = ? AND completed_at IS NULL")
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(id)
            .execute(&state.db)
            .await?;

    // On n'envoie l'email QUE si CET appel a reellement finalise l'audit (une
    // ligne affectee). Un re-POST de l'etape finale (completed_at deja pose)
    // n'affecte aucune ligne : pas de doublon d'email, et pas de course de
    // generation de token entre deux finalisations concurrentes (MIN-03).
    if result.rows_affected() == 0 {
        return Ok(());
    }

    // Envoi fire and forget : on clone l'etat (AppState: Clone) et l'id dans une
    // tache 'static. L'erreur est tracee, jamais propagee a la reponse (AC 21).
    let state_clone = state.clone();
    let id_owned = id.to_string();
    tokio::spawn(async move {
        // Email en FR tant que le rapport est epingle FR (charpente EN prete).
        if let Err(error) =
            crate::email::send_report_link(&state_clone, &id_owned, crate::i18n::Locale::Fr).await
        {
            tracing::error!(audit_id = %id_owned, %error, "echec de l'envoi du lien de rapport");
        }
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_unique_devient_nombre() {
        let v = parse_answers(b"q3_stage=4");
        assert_eq!(v.get("q3_stage"), Some(&Value::Number(4.into())));
    }

    #[test]
    fn checkbox_repete_devient_tableau() {
        let v = parse_answers(b"q6_stack=python&q6_stack=cloud");
        assert_eq!(
            v.get("q6_stack"),
            Some(&serde_json::json!(["python", "cloud"]))
        );
    }

    #[test]
    fn enum_reste_chaine() {
        let v = parse_answers(b"q14_sponsor=comex");
        assert_eq!(v.get("q14_sponsor"), Some(&Value::String("comex".into())));
    }

    #[test]
    fn texte_libre_reste_chaine() {
        let v = parse_answers(b"q12_usecase=Automatiser+les+emails");
        assert_eq!(
            v.get("q12_usecase"),
            Some(&Value::String("Automatiser les emails".into()))
        );
    }

    #[test]
    fn q11_obstacle_arrive_dans_answers_comme_chaine() {
        // Q11 (principal obstacle percu, choix unique) est un select : son code
        // d'option est non numerique, donc parse_answers le laisse en chaine. La
        // reponse doit etre persistee dans answers pour le questionnaire invite
        // etendu, sans coercition numerique.
        let v = parse_answers(b"q11_obstacle=competences");
        assert_eq!(
            v.get("q11_obstacle"),
            Some(&Value::String("competences".into()))
        );
        assert!(
            !v.get("q11_obstacle").expect("q11 present").is_number(),
            "q11_obstacle ne doit jamais etre coercee en nombre"
        );
    }

    #[test]
    fn q11_obstacle_coexiste_avec_les_autres_reponses_de_l_etape() {
        // Soumission realiste de l'etape 2 : Q11 cohabite avec un slider (coerce
        // en nombre) et le budget. On verrouille que la coexistence preserve le
        // typage chaine de q11_obstacle.
        let v = parse_answers(b"q10_budget=3&q11_obstacle=budget&q9_culture=4");
        assert_eq!(v.get("q11_obstacle"), Some(&Value::String("budget".into())));
        assert_eq!(v.get("q10_budget"), Some(&Value::Number(3.into())));
        assert_eq!(v.get("q9_culture"), Some(&Value::Number(4.into())));
    }

    #[test]
    fn enum_underscore_reste_chaine() {
        let v = parse_answers(b"q15_horizon=3_6");
        assert_eq!(v.get("q15_horizon"), Some(&Value::String("3_6".into())));
    }

    #[test]
    fn corps_vide_donne_objet_vide() {
        let v = parse_answers(b"");
        assert_eq!(v, serde_json::json!({}));
    }

    // --- Cas limites supplementaires de parse_answers ---

    #[test]
    fn valeur_vide_reste_chaine_vide() {
        // `q3_stage=` : une seule occurrence, valeur vide. La chaine vide ne
        // parse pas en i64, donc reste une chaine vide (pas un nombre, pas 0).
        let v = parse_answers(b"q3_stage=");
        assert_eq!(v.get("q3_stage"), Some(&Value::String(String::new())));
    }

    #[test]
    fn cle_sans_valeur_reste_chaine_vide() {
        // `q3_stage` sans `=` : form_urlencoded fournit une valeur vide.
        let v = parse_answers(b"q3_stage");
        assert_eq!(v.get("q3_stage"), Some(&Value::String(String::new())));
    }

    #[test]
    fn valeur_negative_devient_nombre() {
        // Un entier negatif parse integralement en i64, donc reste un nombre.
        let v = parse_answers(b"k=-42");
        assert_eq!(v.get("k"), Some(&Value::Number((-42i64).into())));
    }

    #[test]
    fn valeur_tres_grande_hors_i64_reste_chaine() {
        // Un nombre qui deborde i64 ne parse pas en i64 et reste donc une chaine
        // (pas de panic, pas de troncature silencieuse).
        let big = "99999999999999999999999999";
        let body = format!("k={}", big);
        let v = parse_answers(body.as_bytes());
        assert_eq!(v.get("k"), Some(&Value::String(big.into())));
    }

    #[test]
    fn decimal_reste_chaine() {
        // "3.5" ne parse pas en i64 : reste une chaine, pas une troncature a 3.
        let v = parse_answers(b"k=3.5");
        assert_eq!(v.get("k"), Some(&Value::String("3.5".into())));
    }

    #[test]
    fn ordre_des_cles_est_alphabetique_pas_ordre_d_apparition() {
        // La sortie passe par un serde_json::Map (BTreeMap, feature
        // preserve_order absente) qui trie les cles alphabetiquement : l'ordre
        // d'apparition "b, a, c" ressort donc "a, b, c". Sans impact
        // fonctionnel, le scoring lit chaque reponse par cle, jamais par
        // position (voir le doc-comment de parse_answers). Ce test verrouille
        // ce comportement.
        let v = parse_answers(b"b=1&a=2&c=3");
        let keys: Vec<&String> = v.as_object().expect("objet attendu").keys().collect();
        assert_eq!(keys, vec!["a", "b", "c"]);
    }

    #[test]
    fn checkbox_a_une_seule_coche_reste_chaine() {
        // Une seule occurrence d'une checkbox arrive en chaine (le scoring
        // tolere ce cas et compte une case). Verrouille la frontiere mono/multi.
        let v = parse_answers(b"q6_stack=cloud");
        assert_eq!(v.get("q6_stack"), Some(&Value::String("cloud".into())));
    }

    #[test]
    fn nouvelles_questions_q5b_q7b_q9b_typees_en_nombre() {
        // Spec 11 + spec 05 : les trois nouveaux sliders (q5b_data_gov,
        // q7b_talent_training, q9b_culture_exec) sont des occurrences uniques a
        // valeur numerique. parse_answers, generique, doit les coercer en
        // Value::Number et PAS les laisser en chaine, exactement comme q3 a q10.
        // C'est ce typage entier qui permet a slider_avg_present de les lire via
        // has_slider et de les agreger dans data/talent/culture.
        let v = parse_answers(b"q5b_data_gov=4&q7b_talent_training=3&q9b_culture_exec=5");
        assert_eq!(
            v.get("q5b_data_gov"),
            Some(&Value::Number(4.into())),
            "q5b_data_gov doit etre un Number, pas une chaine"
        );
        assert_eq!(
            v.get("q7b_talent_training"),
            Some(&Value::Number(3.into())),
            "q7b_talent_training doit etre un Number, pas une chaine"
        );
        assert_eq!(
            v.get("q9b_culture_exec"),
            Some(&Value::Number(5.into())),
            "q9b_culture_exec doit etre un Number, pas une chaine"
        );
    }

    // --- read_signals : lecture defensive des signaux secondaires ---

    #[test]
    fn read_signals_expose_les_deux_signaux_presents() {
        let enrichment = serde_json::json!({
            "github": { "org_login": "lunatech" },
            "website": { "url": "https://lunatech.com" }
        });
        let signals = read_signals(&enrichment);
        assert_eq!(signals.github_org, Some("lunatech".to_string()));
        assert_eq!(
            signals.website_url,
            Some("https://lunatech.com".to_string())
        );
    }

    #[test]
    fn read_signals_cles_absentes_donnent_none() {
        let signals = read_signals(&serde_json::json!({}));
        assert_eq!(signals.github_org, None);
        assert_eq!(signals.website_url, None);
    }

    #[test]
    fn read_signals_null_donne_none() {
        let enrichment = serde_json::json!({
            "github": { "org_login": null },
            "website": { "url": null }
        });
        let signals = read_signals(&enrichment);
        assert_eq!(signals.github_org, None);
        assert_eq!(signals.website_url, None);
    }

    #[test]
    fn read_signals_chaines_vides_donnent_none() {
        // Chaines vides, dont une faite uniquement d'espaces (vide apres trim).
        let enrichment = serde_json::json!({
            "github": { "org_login": "" },
            "website": { "url": "   " }
        });
        let signals = read_signals(&enrichment);
        assert_eq!(signals.github_org, None);
        assert_eq!(signals.website_url, None);
    }

    #[test]
    fn read_signals_types_inattendus_donnent_none_sans_panic() {
        // github est un scalaire (pas un objet), website.url est un nombre.
        let enrichment = serde_json::json!({
            "github": 42,
            "website": { "url": 1234 }
        });
        let signals = read_signals(&enrichment);
        assert_eq!(signals.github_org, None);
        assert_eq!(signals.website_url, None);
    }

    #[test]
    fn read_signals_blob_scalaire_donne_none_sans_panic() {
        // Le blob entier est une chaine au lieu d'un objet : aucune panic.
        let signals = read_signals(&serde_json::json!("blob"));
        assert_eq!(signals.github_org, None);
        assert_eq!(signals.website_url, None);
    }

    // --- size_bucket_to_option : table de correspondance taille ---

    #[test]
    fn size_bucket_to_option_codes_connus() {
        assert_eq!(size_bucket_to_option("TPE"), Some("<10"));
        assert_eq!(size_bucket_to_option("PE"), Some("10-49"));
        assert_eq!(size_bucket_to_option("ME"), Some("50-249"));
        // ETI couvre 250 a 4999 salaries (INSEE) ; defaut conservateur au palier bas.
        assert_eq!(size_bucket_to_option("ETI"), Some("250-999"));
        assert_eq!(size_bucket_to_option("GE"), Some("5000+"));
    }

    #[test]
    fn size_bucket_to_option_code_inconnu_ou_vide_donne_none() {
        assert_eq!(size_bucket_to_option("PME"), None);
        assert_eq!(size_bucket_to_option(""), None);
    }

    // --- resolve_size_bucket : cascade colonne puis enrichment ---

    /// Construit un `Assessment` minimal pour les tests de resolution.
    fn assessment_avec(size_bucket: Option<&str>, enrichment: Value) -> Assessment {
        Assessment {
            id: "test-id".to_string(),
            siren: "123456789".to_string(),
            company_name: "Acme SARL".to_string(),
            naf_code: None,
            size_bucket: size_bucket.map(String::from),
            answers: serde_json::json!({}),
            enrichment,
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    #[test]
    fn resolve_size_bucket_colonne_prioritaire_sur_enrichment() {
        let a = assessment_avec(
            Some("GE"),
            serde_json::json!({ "sirene": { "size_bucket": "PE" } }),
        );
        assert_eq!(resolve_size_bucket(&a), Some("GE".to_string()));
    }

    #[test]
    fn resolve_size_bucket_repli_enrichment_quand_colonne_absente() {
        // Colonne None : on descend dans sirene, puis dans company.
        let a = assessment_avec(
            None,
            serde_json::json!({ "sirene": { "size_bucket": "ME" } }),
        );
        assert_eq!(resolve_size_bucket(&a), Some("ME".to_string()));

        let b = assessment_avec(
            None,
            serde_json::json!({ "sirene": {}, "company": { "size_bucket": "ETI" } }),
        );
        assert_eq!(resolve_size_bucket(&b), Some("ETI".to_string()));
    }

    #[test]
    fn resolve_size_bucket_none_si_absent_partout() {
        let a = assessment_avec(None, serde_json::json!({}));
        assert_eq!(resolve_size_bucket(&a), None);
    }

    // --- build_confirm_template : assemblage de l'etape de confirmation ---

    #[test]
    fn build_confirm_template_assemble_profil_signaux_et_taille() {
        let enrichment = serde_json::json!({
            "sirene": { "size_bucket": "ME", "naf_code": "6201Z" },
            "github": { "org_login": "lunatech" },
            "website": { "url": "https://lunatech.com" }
        });
        let assessment = assessment_avec(None, enrichment);

        let tpl = build_confirm_template(&assessment, 2026, "#7a1f2b".to_string());

        assert_eq!(tpl.step, 1);
        assert_eq!(tpl.company_name, "Acme SARL");
        // Le profil est derive (Some) et porte la taille resolue.
        let profile = tpl.profile.expect("profil attendu a la confirmation");
        assert_eq!(profile.size_label.as_deref(), Some("Moyenne entreprise"));
        // ME -> option 50-249 (table de correspondance).
        assert_eq!(tpl.prefilled_size.as_deref(), Some("50-249"));
        assert_eq!(tpl.github_org.as_deref(), Some("lunatech"));
        assert_eq!(tpl.website_url.as_deref(), Some("https://lunatech.com"));
    }

    #[test]
    fn build_confirm_template_colonne_size_bucket_pre_remplit_la_taille() {
        // La taille vient de la colonne assessment.size_bucket (cascade en tete).
        let assessment = assessment_avec(Some("GE"), serde_json::json!({}));

        let tpl = build_confirm_template(&assessment, 2026, "#000".to_string());

        assert_eq!(tpl.prefilled_size.as_deref(), Some("5000+"));
    }

    #[test]
    fn build_confirm_template_degrade_enrichment_vide() {
        // Blob vide : profil reduit aux faits obligatoires, signaux et taille None.
        let assessment = assessment_avec(None, serde_json::json!({}));

        let tpl = build_confirm_template(&assessment, 2026, "#000".to_string());

        let profile = tpl.profile.expect("profil construisible meme degrade");
        assert_eq!(profile.company_name, "Acme SARL");
        assert_eq!(profile.siren, "123456789");
        assert_eq!(profile.size_label, None);
        assert_eq!(tpl.prefilled_size, None);
        assert_eq!(tpl.github_org, None);
        assert_eq!(tpl.website_url, None);
    }

    // --- T-09-06 : pre-remplissage taille absent (lacune ciblee) ---

    #[test]
    fn prefilled_size_none_quand_taille_absente_mais_autres_signaux_presents() {
        // L'enrichment porte des faits (naf, github, site) mais AUCUNE taille,
        // ni en colonne ni dans sirene/company : la question de taille ne doit
        // recevoir aucune pre-selection (graceful degradation), independamment
        // du reste de l'encart qui, lui, reste rempli.
        let enrichment = serde_json::json!({
            "sirene": { "naf_code": "6201Z" },
            "github": { "org_login": "lunatech" },
            "website": { "url": "https://lunatech.com" }
        });
        let assessment = assessment_avec(None, enrichment);

        let tpl = build_confirm_template(&assessment, 2026, "#000".to_string());

        // Cible du test : aucune taille resolue => aucune pre-selection.
        assert_eq!(tpl.prefilled_size, None);
        // Le reste de l'encart reste renseigne (preuve que le None taille n'est
        // pas du a un enrichment globalement vide).
        let profile = tpl.profile.expect("profil attendu");
        assert_eq!(profile.size_label, None);
        assert_eq!(
            profile.naf_label.as_deref(),
            Some("Information et communication")
        );
        assert_eq!(tpl.github_org.as_deref(), Some("lunatech"));
    }

    // --- T-09-06 : non regression typage q1_size (spec 05), POINT CRITIQUE ---

    #[test]
    fn q1_size_reste_chaine_apres_parse_answers_jamais_coercee() {
        // Verrou de non regression du typage (spec 05) : les valeurs reelles de
        // la question de taille du formulaire contiennent toutes des caracteres
        // non numeriques (tiret, `<`, `+`) et ne doivent JAMAIS etre coercees en
        // entier par parse_answers. Si le pre-remplissage introduisait une
        // coercition, le pont vers le scoring et l'affichage casseraient.
        //
        // Note encodage : en x-www-form-urlencoded, `+` represente un espace, la
        // valeur litterale `5000+` s'ecrit donc `5000%2B`. On teste les deux
        // formes pour `5000+` afin de couvrir le corps reel emis par le
        // navigateur (option value="5000+").
        let cas: &[(&[u8], &str)] = &[
            (b"q1_size=50-249", "50-249"),
            (b"q1_size=%3C10", "<10"),
            (b"q1_size=10-49", "10-49"),
            (b"q1_size=250-999", "250-999"),
            (b"q1_size=5000%2B", "5000+"),
        ];

        for (body, attendu) in cas {
            let v = parse_answers(body);
            let valeur = v.get("q1_size").expect("q1_size present");
            assert_eq!(
                valeur,
                &Value::String((*attendu).to_string()),
                "q1_size={} doit rester une chaine, obtenu {:?}",
                attendu,
                valeur
            );
            // Garde explicite : jamais un nombre, meme pas par accident.
            assert!(
                !valeur.is_number(),
                "q1_size={} ne doit jamais etre un Number, obtenu {:?}",
                attendu,
                valeur
            );
        }
    }

    #[test]
    fn q1_size_reste_chaine_dans_une_soumission_complete() {
        // Soumission realiste de l'etape de confirmation : la taille cohabite
        // avec un slider (coerce en nombre) et une confirmation. On verrouille
        // que la coexistence n'altere pas le typage de q1_size, qui reste une
        // chaine, tandis que le slider devient bien un nombre.
        let v = parse_answers(b"q1_confirm=oui&q1_size=50-249&q3_stage=4");

        assert_eq!(
            v.get("q1_size"),
            Some(&Value::String("50-249".to_string())),
            "q1_size doit rester chaine meme entoure d'autres champs"
        );
        assert_eq!(v.get("q1_confirm"), Some(&Value::String("oui".to_string())));
        // Temoin : le slider, lui, est bien coerce en nombre (contrat spec 05).
        assert_eq!(v.get("q3_stage"), Some(&Value::Number(4.into())));
    }

    // --- T-09-06 : coherence encart (size_label) et pre-selection (prefilled_size) ---

    #[test]
    fn encart_et_preselection_derivent_de_la_meme_cascade_de_taille() {
        // Pour un meme Assessment, le libelle de l'encart (profile.size_label,
        // derive par company_profile) et la pre-selection de la question
        // (prefilled_size, derive par resolve_size_bucket + size_bucket_to_option)
        // doivent rester coherents : tous deux partent du meme code de tranche.
        // On verifie qu'ils ne divergent pas sur plusieurs codes.
        let cas = [
            ("TPE", "Tr\u{e8}s petite entreprise", "<10"),
            ("PE", "Petite entreprise", "10-49"),
            ("ME", "Moyenne entreprise", "50-249"),
            ("ETI", "Entreprise de taille interm\u{e9}diaire", "250-999"),
            ("GE", "Grande entreprise", "5000+"),
        ];

        for (bucket, libelle_attendu, option_attendue) in cas {
            let enrichment = serde_json::json!({ "sirene": { "size_bucket": bucket } });
            let assessment = assessment_avec(None, enrichment);

            let tpl = build_confirm_template(&assessment, 2026, "#000".to_string());

            let profile = tpl.profile.expect("profil attendu");
            assert_eq!(
                profile.size_label.as_deref(),
                Some(libelle_attendu),
                "size_label incoherent pour {}",
                bucket
            );
            assert_eq!(
                tpl.prefilled_size.as_deref(),
                Some(option_attendue),
                "prefilled_size incoherent pour {}",
                bucket
            );
            // Les deux doivent etre Some ensemble (jamais l'un sans l'autre pour
            // un code de tranche connu).
            assert!(
                profile.size_label.is_some() && tpl.prefilled_size.is_some(),
                "encart et pre-selection doivent etre presents ensemble pour {}",
                bucket
            );
        }
    }

    // --- T-03-24 : finalisation de l'audit (completed_at + idempotence) ---

    /// AppState de test avec une SQLite en memoire (une seule connexion) et un
    /// StubProvider email, suffisant pour exercer finalize_audit.
    async fn state_finalize() -> AppState {
        use std::sync::Arc;
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture SQLite memoire");
        sqlx::query(
            "CREATE TABLE assessment (\
                 id TEXT PRIMARY KEY, siren TEXT NOT NULL, company_name TEXT NOT NULL, \
                 naf_code TEXT, size_bucket TEXT, created_at TEXT, answers TEXT, \
                 enrichment TEXT, email TEXT, consent_recontact INTEGER, completed_at TEXT, \
                 report_token TEXT, report_token_expires_at TEXT, report_token_locale TEXT)",
        )
        .execute(&db)
        .await
        .expect("creation table assessment");
        sqlx::query(
            "INSERT INTO assessment (id, siren, company_name, answers, enrichment, email, consent_recontact, created_at, completed_at) \
             VALUES ('fin-1', '123456789', 'Acme', '{}', '{}', NULL, 0, datetime('now'), NULL)",
        )
        .execute(&db)
        .await
        .expect("insertion audit");
        AppState {
            config: crate::config::AppConfig::for_tests(),
            db,
            http: reqwest::Client::new(),
            token_cache: Arc::new(tokio::sync::RwLock::new(None)),
            email: Arc::new(crate::email::StubProvider::new()),
        }
    }

    async fn completed_at(state: &AppState) -> Option<String> {
        let row: (Option<String>,) =
            sqlx::query_as("SELECT completed_at FROM assessment WHERE id = 'fin-1'")
                .fetch_one(&state.db)
                .await
                .expect("lecture completed_at");
        row.0
    }

    // --- T-03-24 / AC 21 : graceful degradation sur echec d'envoi email -------

    /// Provider email qui echoue systematiquement, pour exercer la degradation
    /// gracieuse (AC 21) : tout envoi renvoie une `AppError::EmailSend`.
    #[derive(Clone, Default)]
    struct FailingProvider;

    #[axum::async_trait]
    impl crate::email::EmailProvider for FailingProvider {
        async fn send(&self, _msg: &crate::email::OutgoingEmail) -> AppResult<()> {
            Err(AppError::EmailSend("provider de test en echec".to_string()))
        }
    }

    /// `AppState` de test base sur la meme SQLite memoire que `state_finalize`,
    /// mais cable sur un provider email donne (ici `FailingProvider`). L'audit
    /// insere porte une adresse email, condition pour que `send_report_link`
    /// tente reellement un envoi (et donc echoue avec le provider en echec).
    async fn state_finalize_avec_provider(
        provider: std::sync::Arc<dyn crate::email::EmailProvider>,
    ) -> AppState {
        let base = state_finalize().await;
        // L'audit doit porter une adresse pour que l'envoi soit tente.
        sqlx::query("UPDATE assessment SET email = 'client@example.test' WHERE id = 'fin-1'")
            .execute(&base.db)
            .await
            .expect("ajout email sur l'audit");
        AppState {
            email: provider,
            ..base
        }
    }

    // AC 21 : meme si l'envoi du lien echoue cote provider, send_report_link doit
    // remonter une AppError::EmailSend PROPRE (pas une panique), de sorte que la
    // tache fire and forget de finalize_audit puisse la tracer sans casser le
    // parcours. On verifie ici le contrat de l'etape atteignable directement.
    #[tokio::test]
    async fn send_report_link_remonte_une_erreur_propre_si_le_provider_echoue() {
        let state = state_finalize_avec_provider(std::sync::Arc::new(FailingProvider)).await;

        let resultat =
            crate::email::send_report_link(&state, "fin-1", crate::i18n::Locale::Fr).await;

        match resultat {
            Err(AppError::EmailSend(_)) => {}
            autre => panic!("EmailSend attendue sur provider en echec, obtenu {autre:?}"),
        }
    }

    // AC 21 : finalize_audit ne doit JAMAIS echouer a cause de l'envoi email.
    // L'envoi est fire and forget (tokio::spawn) : meme avec un provider qui
    // echoue systematiquement, finalize_audit retourne Ok ET pose completed_at.
    // Le parcours utilisateur n'est pas interrompu (graceful degradation).
    #[tokio::test]
    async fn finalize_audit_reste_ok_si_le_provider_email_echoue() {
        let state = state_finalize_avec_provider(std::sync::Arc::new(FailingProvider)).await;
        assert!(
            completed_at(&state).await.is_none(),
            "completed_at nul au depart"
        );

        // La finalisation doit reussir independamment de l'echec d'envoi.
        finalize_audit(&state, "fin-1")
            .await
            .expect("finalize_audit doit rester Ok malgre l'echec d'envoi (AC 21)");

        // completed_at est bien pose : le parcours est mene a son terme.
        let posed = completed_at(&state)
            .await
            .expect("completed_at doit etre pose meme si l'email echoue");
        assert!(
            chrono::DateTime::parse_from_rfc3339(&posed).is_ok(),
            "completed_at doit etre une date RFC 3339, obtenu {posed:?}"
        );

        // La tache d'envoi est spawnee (fire and forget) : on lui laisse une
        // occasion de s'executer pour que l'echec soit reellement declenche,
        // sans dependre d'un delai (yield cooperatif, pas de sleep).
        tokio::task::yield_now().await;
    }

    #[tokio::test]
    async fn finalize_audit_pose_completed_at() {
        let state = state_finalize().await;
        assert!(
            completed_at(&state).await.is_none(),
            "completed_at nul au depart"
        );

        finalize_audit(&state, "fin-1").await.expect("finalisation");

        let posed = completed_at(&state).await.expect("completed_at pose");
        // ISO 8601 (RFC 3339) : on doit pouvoir le reparser sans perte.
        assert!(
            chrono::DateTime::parse_from_rfc3339(&posed).is_ok(),
            "completed_at doit etre une date RFC 3339, obtenu {posed:?}"
        );
    }

    #[tokio::test]
    async fn finalize_audit_est_idempotent_sur_completed_at() {
        let state = state_finalize().await;
        finalize_audit(&state, "fin-1")
            .await
            .expect("1ere finalisation");
        let premier = completed_at(&state).await.expect("completed_at pose");

        // Deuxieme appel : ne doit PAS ecraser la date (WHERE completed_at IS NULL).
        finalize_audit(&state, "fin-1")
            .await
            .expect("2eme finalisation");
        let second = completed_at(&state)
            .await
            .expect("completed_at toujours pose");

        assert_eq!(
            premier, second,
            "completed_at ne doit jamais etre ecrase (idempotence de la reference)"
        );
    }

    // --- Pont parse_answers -> scoring (le coeur du bug, de bout en bout) ---

    #[test]
    fn pont_parse_answers_vers_scoring_coherent() {
        use crate::scoring::dimensions::from_answers;

        // Soumission realiste telle que le navigateur l'emet : sliders en
        // chaines numeriques (occurrence unique) et checkbox en cles repetees.
        let answers = parse_answers(b"q3_stage=4&q5_data=5&q6_stack=a&q6_stack=b&q6_stack=c");

        let dims = from_answers(&answers);

        // slider 4 -> 75, slider 5 -> 100, checkbox 3/5 -> 60.
        // Si le pont chaine -> nombre -> score etait casse, ces valeurs seraient
        // a 50 (neutre slider) ou 0 (checkbox), pas a ce qu'on attend.
        assert_eq!(dims.data, 100.0, "slider 5 doit donner 100");
        assert_eq!(dims.infrastructure, 60.0, "3 cases sur 5 doivent donner 60");
        // q3_stage=4 contribue a strategy (moyenne avec q4 et q10 absents = neutre 50).
        // (75 + 50 + 50) / 3 = 58.33...
        assert!(
            (dims.strategy - 58.333_3).abs() < 0.01,
            "strategy attendue ~58.33, obtenue {}",
            dims.strategy
        );
    }
}
