//! Questionnaire en 4 étapes (Confirm, Self-eval, Use case, Submit).
//!
//! GET  /audit/:id/step/:n  affiche l'étape
//! POST /audit/:id/step/:n  sauvegarde puis redirige vers step n+1 ou /result

use crate::{
    error::{AppError, AppResult},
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
}

pub async fn show_step(
    State(state): State<AppState>,
    Path((id, n)): Path<(String, u8)>,
) -> AppResult<Response> {
    if !(1..=3).contains(&n) {
        return Err(AppError::NotFound);
    }

    let row: (String,) = sqlx::query_as("SELECT company_name FROM assessment WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::NotFound)?;

    let tpl = StepTemplate {
        audit_id: id,
        step: n,
        total_steps: 3,
        progress_pct: (n as u32 * 100 / 3) as u8,
        company_name: row.0,
        primary_color: state.config.company_primary_color.clone(),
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

    let next = match n {
        1 | 2 => format!("/audit/{}/step/{}", id, n + 1),
        3 => format!("/audit/{}/result", id),
        _ => return Err(AppError::NotFound),
    };
    Ok(Redirect::to(&next))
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

    // --- Pont parse_answers -> scoring (le coeur du bug, de bout en bout) ---

    #[test]
    fn pont_parse_answers_vers_scoring_coherent() {
        use crate::scoring::dimensions::from_answers;

        // Soumission realiste telle que le navigateur l'emet : sliders en
        // chaines numeriques (occurrence unique) et checkbox en cles repetees.
        let answers =
            parse_answers(b"q3_stage=4&q5_data=5&q6_stack=a&q6_stack=b&q6_stack=c");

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
