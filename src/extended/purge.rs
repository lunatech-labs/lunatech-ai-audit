//! Purge RGPD des donnees nominatives a J+30 (T-02-12).
//!
//! Pour toute campagne dont le rapport a ete envoye il y a plus de 30 jours
//! (`state = 'report_sent'` et `report_sent_at < now - 30 jours`), on efface les
//! donnees nominatives : `campaign.commissioner_email`, ainsi que les
//! `invitation.token` et `invitation.invitee_email`. La campagne passe a l'etat
//! `purged` avec `purged_at = now`.
//!
//! Les `extended_response` ne sont PAS supprimees : elles sont anonymes par
//! construction (rattachees au seul `role`, jamais a un token ni a un email,
//! voir `migrations/0005_add_extended_audit.sql`). Les agregats de consensus
//! restent donc exploitables apres purge.
//!
//! Idempotence : le filtre sur `state = 'report_sent'` exclut les campagnes deja
//! `purged`. Une campagne purgee n'a plus de donnees nominatives et n'est plus
//! reprise par une seconde passe.
//!
//! Voir `specs/02-multi-respondent/plan.md`, section "Purge RGPD".

use chrono::{DateTime, Duration, Utc};

use crate::error::AppResult;
use crate::AppState;

/// Delai de retention des donnees nominatives apres envoi du rapport (jours).
const RETENTION_DAYS: i64 = 30;

/// Purge les donnees nominatives des campagnes dont le rapport a plus de 30
/// jours. Renvoie le nombre de campagnes effectivement purgees.
///
/// `now` est injecte pour la testabilite. La purge se fait en deux UPDATE dans
/// une transaction : d'abord les invitations (token + email a NULL), puis les
/// campagnes (email commanditaire a NULL, `state = 'purged'`, `purged_at`). Le
/// meme predicat de selection (`state = 'report_sent'` et `report_sent_at` hors
/// fenetre) borne les deux UPDATE.
pub async fn purge_expired(state: &AppState, now: DateTime<Utc>) -> AppResult<u64> {
    let cutoff = (now - Duration::days(RETENTION_DAYS)).to_rfc3339();
    let mut tx = state.db.begin().await?;

    // Sous-requete des campagnes dues, partagee par les deux UPDATE.
    let due_subquery = "SELECT id FROM campaign \
                        WHERE state = 'report_sent' AND report_sent_at < ?";

    sqlx::query(&format!(
        "UPDATE invitation SET token = NULL, invitee_email = NULL \
         WHERE campaign_id IN ({due_subquery})"
    ))
    .bind(&cutoff)
    .execute(&mut *tx)
    .await?;

    // AC #9 : "purge des emails ET UUID". On nullifie aussi le report_token de
    // la campagne (deja expire a J+30, mais on le retire pour une purge stricte
    // de tout jeton, conformement a la formulation de la spec).
    let purged = sqlx::query(
        "UPDATE campaign \
         SET commissioner_email = NULL, report_token = NULL, report_token_expires_at = NULL, \
             state = 'purged', purged_at = ? \
         WHERE state = 'report_sent' AND report_sent_at < ?",
    )
    .bind(now.to_rfc3339())
    .bind(&cutoff)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    tx.commit().await?;
    Ok(purged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::email::StubProvider;
    use crate::extended::campaign::CampaignState;
    use crate::extended::invitation::Role;
    use crate::extended::{campaign, invitation, response};
    use crate::i18n::Locale;
    use serde_json::json;
    use sqlx::SqlitePool;
    use std::sync::Arc;

    async fn state_de_test() -> AppState {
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

        AppState {
            config: AppConfig::for_tests(),
            db,
            http: reqwest::Client::new(),
            token_cache: Arc::new(tokio::sync::RwLock::new(None)),
            email: Arc::new(StubProvider::new()),
        }
    }

    /// Cree une campagne `report_sent` avec un `report_sent_at` donne, une
    /// invitation nominative et une reponse agregee. Renvoie l'id de campagne.
    async fn campagne_report_sent(db: &SqlitePool, report_sent_at: DateTime<Utc>) -> String {
        let c = campaign::insert(
            db,
            "a1",
            "123456789",
            "boss@example.test",
            Locale::Fr,
            report_sent_at - Duration::days(7),
        )
        .await
        .unwrap();

        invitation::insert(db, &c.id, Role::Decideur, Some("invite@example.test"))
            .await
            .unwrap();
        response::insert(
            db,
            &c.id,
            Role::Decideur,
            &json!({"q3_stage": 3}),
            None,
            Utc::now(),
        )
        .await
        .unwrap();

        sqlx::query("UPDATE campaign SET state = 'report_sent', report_sent_at = ? WHERE id = ?")
            .bind(report_sent_at.to_rfc3339())
            .bind(&c.id)
            .execute(db)
            .await
            .unwrap();

        c.id
    }

    #[tokio::test]
    async fn purge_efface_le_nominatif_au_dela_de_30_jours() {
        let state = state_de_test().await;
        let now = Utc::now();
        let cid = campagne_report_sent(&state.db, now - Duration::days(31)).await;

        let purged = purge_expired(&state, now).await.unwrap();
        assert_eq!(purged, 1);

        // Donnees nominatives effacees, etat purged.
        let c = campaign::find_by_id(&state.db, &cid)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::Purged);
        assert!(c.commissioner_email.is_none());
        assert!(c.purged_at.is_some());

        let (token, email): (Option<String>, Option<String>) =
            sqlx::query_as("SELECT token, invitee_email FROM invitation WHERE campaign_id = ?")
                .bind(&cid)
                .fetch_one(&state.db)
                .await
                .unwrap();
        assert!(token.is_none());
        assert!(email.is_none());

        // La reponse agregee subsiste.
        let responses = response::list_by_campaign(&state.db, &cid).await.unwrap();
        assert_eq!(responses.len(), 1);
    }

    #[tokio::test]
    async fn purge_ne_touche_pas_avant_30_jours() {
        let state = state_de_test().await;
        let now = Utc::now();
        let cid = campagne_report_sent(&state.db, now - Duration::days(29)).await;

        let purged = purge_expired(&state, now).await.unwrap();
        assert_eq!(purged, 0);

        let c = campaign::find_by_id(&state.db, &cid)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::ReportSent);
        assert_eq!(c.commissioner_email.as_deref(), Some("boss@example.test"));
    }

    #[tokio::test]
    async fn purge_idempotente() {
        let state = state_de_test().await;
        let now = Utc::now();
        let cid = campagne_report_sent(&state.db, now - Duration::days(40)).await;

        assert_eq!(purge_expired(&state, now).await.unwrap(), 1);
        // Seconde passe : la campagne est deja purged, rien a refaire.
        assert_eq!(purge_expired(&state, now).await.unwrap(), 0);

        let c = campaign::find_by_id(&state.db, &cid)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.state, CampaignState::Purged);
        assert!(c.commissioner_email.is_none());
    }
}
