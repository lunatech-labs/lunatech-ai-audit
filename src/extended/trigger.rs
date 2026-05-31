//! Declencheur de cloture d'une campagne d'audit etendu (T-02-09).
//!
//! Critere de cloture (AC #7) : au moins 3 invites ont repondu OU la fenetre de
//! 7 jours depuis `opened_at` est ecoulee. La regle est portee par une fonction
//! pure `should_close` (le `now` est injecte, aucune dependance au temps
//! systeme) pour rester testable sans DB ni horloge.
//!
//! La transition d'etat `close_and_mark` est idempotente : elle ne reclot pas
//! une campagne deja close ou plus avancee dans son cycle de vie.
//!
//! Voir `specs/02-multi-respondent/plan.md`, section "Declenchement differe".

use chrono::{DateTime, Duration, Utc};
use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::extended::campaign::{Campaign, CampaignState};

/// Seuil de reponses qui declenche la cloture par volume (AC #7).
pub const RESPONSE_THRESHOLD: usize = 3;

/// Duree de la fenetre de campagne avant cloture par delai (AC #7).
const CAMPAIGN_WINDOW_DAYS: i64 = 7;

/// Vrai si la campagne doit etre close maintenant.
///
/// Fonction pure : vrai si `responses_count >= 3` (cloture par volume) OU si
/// `now` a atteint l'echeance `opened_at + 7 jours` (cloture par delai). La
/// borne du delai est inclusive : exactement a J+7, la campagne se clot.
///
/// `now` est injecte, aucune lecture d'horloge interne, pour une table de cas
/// reproductible.
pub fn should_close(campaign: &Campaign, responses_count: usize, now: DateTime<Utc>) -> bool {
    let deadline = campaign.opened_at + Duration::days(CAMPAIGN_WINDOW_DAYS);
    responses_count >= RESPONSE_THRESHOLD || now >= deadline
}

/// Clot une campagne si le critere est atteint, de maniere idempotente.
///
/// - Si la campagne n'est pas en etat `Open`, on ne fait rien et on renvoie
///   l'etat courant (idempotence : une campagne deja `Closed`, `ReportSent` ou
///   `Purged` n'est jamais reclose).
/// - Si elle est `Open` mais que `should_close` est faux, on la laisse `Open`.
/// - Sinon on passe `state = 'closed'`, on pose `closed_at = now` et on renvoie
///   `CampaignState::Closed`.
///
/// La transition se fait par un `UPDATE ... WHERE id = ? AND state = 'open'`,
/// qui ne touche la ligne qu'une seule fois (garde contre le double traitement,
/// plan section "Declenchement differe").
pub async fn close_and_mark(
    db: &SqlitePool,
    campaign: &Campaign,
    responses_count: usize,
    now: DateTime<Utc>,
) -> AppResult<CampaignState> {
    if campaign.state != CampaignState::Open {
        return Ok(campaign.state);
    }

    if !should_close(campaign, responses_count, now) {
        return Ok(CampaignState::Open);
    }

    sqlx::query(
        "UPDATE campaign SET state = 'closed', closed_at = ? WHERE id = ? AND state = 'open'",
    )
    .bind(now.to_rfc3339())
    .bind(&campaign.id)
    .execute(db)
    .await?;

    Ok(CampaignState::Closed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extended::campaign;
    use crate::i18n::Locale;

    fn campagne_ouverte(opened_at: DateTime<Utc>) -> Campaign {
        Campaign {
            id: "c1".to_string(),
            assessment_id: "a1".to_string(),
            siren: "123456789".to_string(),
            commissioner_email: Some("boss@example.test".to_string()),
            locale: Locale::Fr,
            state: CampaignState::Open,
            opened_at,
            closed_at: None,
            report_sent_at: None,
            purged_at: None,
        }
    }

    #[test]
    fn should_close_par_volume() {
        let now = Utc::now();
        let c = campagne_ouverte(now);
        // J+1 : avant l'echeance des 7 jours, seul le volume compte.
        let plus_un_jour = now + Duration::days(1);
        assert!(!should_close(&c, 0, plus_un_jour));
        assert!(!should_close(&c, 1, plus_un_jour));
        assert!(!should_close(&c, 2, plus_un_jour));
        assert!(should_close(&c, 3, plus_un_jour));
        assert!(should_close(&c, 4, plus_un_jour));
    }

    #[test]
    fn should_close_par_delai_bornes_exactes() {
        let opened = Utc::now();
        let c = campagne_ouverte(opened);
        // J+6 : pas encore l'echeance, 0 reponse => false.
        assert!(!should_close(&c, 0, opened + Duration::days(6)));
        // J+7 pile : echeance atteinte (borne inclusive) => true.
        assert!(should_close(&c, 0, opened + Duration::days(7)));
        // Au dela => true.
        assert!(should_close(&c, 0, opened + Duration::days(8)));
    }

    async fn db_de_test() -> SqlitePool {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("ouverture SQLite memoire");
        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .expect("migrations");
        sqlx::query(
            "INSERT INTO assessment (id, siren, company_name, answers, enrichment, created_at) \
             VALUES ('a1', '123456789', 'Acme', '{}', '{}', datetime('now'))",
        )
        .execute(&db)
        .await
        .expect("seed assessment");
        db
    }

    #[tokio::test]
    async fn close_and_mark_idempotent() {
        let db = db_de_test().await;
        let now = Utc::now();
        // Campagne ouverte il y a 8 jours : l'echeance est franchie.
        let c = campaign::insert(
            &db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            now - Duration::days(8),
        )
        .await
        .unwrap();

        // Premiere cloture : passe de Open a Closed.
        let etat = close_and_mark(&db, &c, 0, now).await.unwrap();
        assert_eq!(etat, CampaignState::Closed);

        // Relecture : la campagne est bien close en base.
        let relue = campaign::find_by_id(&db, &c.id).await.unwrap().unwrap();
        assert_eq!(relue.state, CampaignState::Closed);
        assert!(relue.closed_at.is_some());

        // Seconde cloture sur la campagne relue (deja Closed) : sans effet,
        // renvoie l'etat courant sans repasser par un UPDATE de cloture.
        let etat2 = close_and_mark(&db, &relue, 0, now).await.unwrap();
        assert_eq!(etat2, CampaignState::Closed);
    }

    #[tokio::test]
    async fn close_and_mark_ne_clot_pas_si_critere_absent() {
        let db = db_de_test().await;
        let now = Utc::now();
        let c = campaign::insert(&db, "a1", "123456789", "boss@example.test", Locale::Fr, now)
            .await
            .unwrap();

        // J+1, 1 reponse : ni volume ni delai atteint.
        let etat = close_and_mark(&db, &c, 1, now + Duration::days(1))
            .await
            .unwrap();
        assert_eq!(etat, CampaignState::Open);

        let relue = campaign::find_by_id(&db, &c.id).await.unwrap().unwrap();
        assert_eq!(relue.state, CampaignState::Open);
        assert!(relue.closed_at.is_none());
    }
}
