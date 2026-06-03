//! Support de test partage pour les acces base (spec 13, T-13-04).
//!
//! Fournit aux tests un `sqlx::PgPool` pointant sur une base PostgreSQL JETABLE et
//! ISOLEE par test, servie par UN unique conteneur Postgres demarre UNE seule fois
//! pour toute la suite (via `tokio::sync::OnceCell`). Chaque test obtient sa propre
//! base `test_<uuid>` migree, ce qui garantit une isolation totale meme en execution
//! parallele.
//!
//! Prerequis : un moteur de conteneurs (Docker ou Podman) accessible localement.
//! Sous Podman, le reaper Ryuk de testcontainers est instable ; on le desactive donc
//! par defaut. On peut aussi lancer la suite avec :
//! `TESTCONTAINERS_RYUK_DISABLED=true cargo test`.

use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};
use testcontainers::runners::AsyncRunner;
use testcontainers::ContainerAsync;
use testcontainers_modules::postgres::Postgres;
use tokio::sync::OnceCell;
use uuid::Uuid;

/// Conteneur Postgres partage par toute la suite de tests.
///
/// Le handle `ContainerAsync<Postgres>` est garde vivant dans le statique : le
/// dropper stopperait le conteneur. On memorise aussi l'URL admin (base `postgres`)
/// servant a creer les bases ephemeres par test.
struct SharedContainer {
    /// Handle du conteneur, garde vivant pour ne pas stopper Postgres.
    _container: ContainerAsync<Postgres>,
    /// Port hote mappe vers le 5432 du conteneur.
    host_port: u16,
}

/// Conteneur partage, initialise paresseusement a la premiere demande.
static SHARED: OnceCell<SharedContainer> = OnceCell::const_new();

/// Creds par defaut de l'image `testcontainers_modules::postgres::Postgres`.
const PG_USER: &str = "postgres";
const PG_PASSWORD: &str = "postgres";
const PG_ADMIN_DB: &str = "postgres";

/// Demarre (une seule fois) le conteneur Postgres partage et renvoie sa reference.
///
/// En cas d'echec de demarrage (Docker ou Podman absent ou injoignable), on echoue
/// avec un message explicite citant le prerequis. Le panic est tolere ici car il
/// s'agit de code de test, jamais de production.
async fn shared_container() -> &'static SharedContainer {
    SHARED
        .get_or_init(|| async {
            // Ryuk est instable sous Podman ; on le desactive si l'appelant ne l'a
            // pas deja fait. Les bases ephemeres sont nettoyees avec le conteneur en
            // fin de process.
            if std::env::var_os("TESTCONTAINERS_RYUK_DISABLED").is_none() {
                std::env::set_var("TESTCONTAINERS_RYUK_DISABLED", "true");
            }

            let container = Postgres::default().start().await.expect(
                "impossible de demarrer le conteneur Postgres de test : verifier qu'un moteur \
                 de conteneurs (Docker ou Podman) est installe et joignable",
            );

            let host_port = container
                .get_host_port_ipv4(5432)
                .await
                .expect("impossible de recuperer le port hote du conteneur Postgres de test");

            SharedContainer {
                _container: container,
                host_port,
            }
        })
        .await
}

/// URL de connexion vers une base du conteneur partage.
fn database_url(host_port: u16, db_name: &str) -> String {
    format!("postgres://{PG_USER}:{PG_PASSWORD}@127.0.0.1:{host_port}/{db_name}")
}

/// Cree une base PostgreSQL ephemere isolee, applique les migrations et renvoie un
/// pool pointant dessus.
///
/// Chaque appel cree une base `test_<uuid>` distincte : les tests paralleles ne se
/// polluent pas. La base est nettoyee avec le conteneur en fin de suite.
///
/// # Panics
///
/// Panique avec un message clair si le conteneur ne demarre pas, si la base ne peut
/// etre creee, ou si les migrations echouent. Tolere ici car c'est du code de test.
pub async fn isolated_pool() -> PgPool {
    let shared = shared_container().await;

    // On NE peut PAS `CREATE DATABASE` dans une transaction ni depuis une connexion a
    // la base cible : on passe par une connexion courte sur la base d'admin.
    let admin_url = database_url(shared.host_port, PG_ADMIN_DB);
    let mut admin = PgConnection::connect(&admin_url)
        .await
        .expect("connexion a la base d'admin du conteneur Postgres de test impossible");

    // `uuid.simple()` rend un identifiant SQL valide (sans tirets ni prefixe).
    let db_name = format!("test_{}", Uuid::new_v4().simple());
    sqlx::query(&format!("CREATE DATABASE {db_name}"))
        .execute(&mut admin)
        .await
        .expect("creation de la base de test ephemere impossible");

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url(shared.host_port, &db_name))
        .await
        .expect("connexion a la base de test ephemere impossible");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("application des migrations sur la base de test impossible");

    pool
}

/// Comme [`isolated_pool`] mais seede l'assessment de reference `a1`.
///
/// Les tests de l'audit etendu en ont besoin : PostgreSQL applique la contrainte de
/// cle etrangere `campaign.assessment_id -> assessment.id`, contrairement a SQLite
/// qui ne la verifiait pas par defaut.
///
/// # Panics
///
/// Panique si l'insertion de l'assessment de reference echoue (code de test).
pub async fn isolated_pool_with_assessment() -> PgPool {
    let pool = isolated_pool().await;

    sqlx::query(
        "INSERT INTO assessment (id, siren, company_name, answers, enrichment, created_at) \
         VALUES ('a1', '123456789', 'Acme', '{}', '{}', now())",
    )
    .execute(&pool)
    .await
    .expect("insertion de l'assessment de reference 'a1' impossible");

    pool
}

/// Parse un littéral RFC 3339 en `DateTime<Utc>` pour les fixtures de test.
/// Centralise la conversion des dates de test depuis le passage aux colonnes
/// `timestamptz` (spec 13). Panique avec un message clair si le littéral est
/// invalide (code de test).
pub(crate) fn rfc3339(raw: &str) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(raw)
        .expect("date de test RFC 3339 valide")
        .with_timezone(&chrono::Utc)
}

/// Construit un `AppState` de test sur la base fournie, avec un provider email
/// donne. Factorise le litteral repete dans les tests (config de test, client
/// HTTP neuf, cache de token vide).
pub(crate) fn app_state(
    db: sqlx::PgPool,
    email: std::sync::Arc<dyn crate::email::EmailProvider>,
) -> crate::AppState {
    crate::AppState {
        config: crate::config::AppConfig::for_tests(),
        db,
        http: reqwest::Client::new(),
        token_cache: std::sync::Arc::new(tokio::sync::RwLock::new(None)),
        email,
    }
}

/// Seede une campagne en etat `report_sent` (avec une invitation et une reponse)
/// pour `a1`, `report_sent_at` au moment donne. Renvoie l'id de campagne.
pub(crate) async fn seed_campaign_report_sent(
    db: &sqlx::PgPool,
    report_sent_at: chrono::DateTime<chrono::Utc>,
) -> String {
    use crate::extended::invitation::Role;
    use crate::extended::{campaign, invitation, response};
    use crate::i18n::Locale;

    let c = campaign::insert(
        db,
        "a1",
        "123456789",
        "boss@example.test",
        Locale::Fr,
        report_sent_at - chrono::Duration::days(7),
    )
    .await
    .expect("insertion campagne");

    invitation::insert(db, &c.id, Role::Decideur, Some("invite@example.test"))
        .await
        .expect("insertion invitation");
    response::insert(
        db,
        &c.id,
        Role::Decideur,
        &serde_json::json!({"q3_stage": 3}),
        None,
        chrono::Utc::now(),
    )
    .await
    .expect("insertion reponse");

    sqlx::query("UPDATE campaign SET state = 'report_sent', report_sent_at = $1 WHERE id = $2")
        .bind(report_sent_at)
        .bind(&c.id)
        .execute(db)
        .await
        .expect("passage en report_sent");

    c.id
}

/// Jeu de reponses solo COMPLET pour `a1`, memes cles que les fixtures de
/// `report.rs`. Necessaire des qu'un test fait passer l'assessment par
/// `scoring::compute` / `ReportData::build` (scheduler, e2e audit etendu) :
/// un audit aux `answers` vides produirait un score degrade.
pub(crate) fn answers_complet() -> String {
    serde_json::json!({
        "q3_stage": "pilote",
        "q4_roadmap": "oui",
        "q5_data": "partielles",
        "q6_stack": "cloud",
        "q7_talents": "interne",
        "q8_governance": "charte",
        "q9_culture": "ouverte",
        "q10_budget": "alloue",
        "q12_usecase": "Automatiser le support client.",
        "q13_data": "a_nettoyer",
        "q14_sponsor": "comex",
        "q15_horizon": "3_6"
    })
    .to_string()
}

/// Seede l'assessment de reference `a1` en version COMPLETE (answers riches,
/// `completed_at` pose, `naf_code`/`size_bucket` renseignes) sur une base issue
/// d'[`isolated_pool`]. A utiliser quand le test genere un rapport a partir de
/// `a1` (scheduler, parcours e2e). Pour un simple respect de la cle etrangere,
/// preferer [`isolated_pool_with_assessment`], qui seede un `a1` minimal.
///
/// # Panics
///
/// Panique si l'insertion echoue (code de test).
pub(crate) async fn seed_complete_assessment(db: &PgPool) {
    sqlx::query(
        "INSERT INTO assessment \
             (id, siren, company_name, naf_code, size_bucket, answers, enrichment, \
              completed_at, created_at) \
         VALUES ('a1', '123456789', 'Acme', '62.01Z', 'PE', $1, '{}', $2, now())",
    )
    .bind(answers_complet())
    .bind(rfc3339("2026-05-01T10:00:00+00:00"))
    .execute(db)
    .await
    .expect("insertion de l'assessment complet 'a1' impossible");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn isolated_pool_repond_a_select_1() {
        let pool = isolated_pool().await;
        let valeur: i32 = sqlx::query_scalar("SELECT 1")
            .fetch_one(&pool)
            .await
            .expect("SELECT 1 doit reussir");
        assert_eq!(valeur, 1);
    }

    #[tokio::test]
    async fn isolated_pool_with_assessment_seede_a1() {
        let pool = isolated_pool_with_assessment().await;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM assessment WHERE id = 'a1'")
            .fetch_one(&pool)
            .await
            .expect("le comptage de l'assessment 'a1' doit reussir");
        assert_eq!(count, 1);
    }
}

/// Tests de portage du schema vers PostgreSQL (spec 13, T-13-15).
///
/// Deux preoccupations qui n'existaient pas (ou se comportaient differemment)
/// sous SQLite et qui sont les vrais points sensibles du portage :
///
/// 1. La STRUCTURE des migrations appliquees par `sqlx::migrate!` : tables,
///    types de colonnes, NOT NULL, CHECK et surtout l'UNICITE de `report_token`.
///    Sous SQLite les FOREIGN KEY etaient inactives et plusieurs subtilites de
///    typage divergeaient ; on verifie ici le schema reellement materialise par
///    Postgres via `information_schema` / `pg_catalog`.
/// 2. Le typage TEMPOREL : les dates transitent desormais en binaire `timestamptz`
///    et non plus en TEXT/RFC3339. On prouve l'aller-retour sans perte et on
///    verifie les BORNES de purge (J+30) et de cloture (J+7) a la seconde pres,
///    car le portage a deplace ces comparaisons du code Rust (parsing de chaine)
///    vers le moteur SQL et les fonctions de selection.
#[cfg(test)]
mod migration_tests {
    use super::*;
    use crate::email::StubProvider;
    use crate::extended::campaign::{self, Campaign, CampaignState};
    use crate::extended::purge;
    use crate::extended::trigger;
    use crate::i18n::Locale;
    use crate::AppState;
    use chrono::{DateTime, Duration, SubsecRound, TimeZone, Utc};
    use std::sync::Arc;

    /// Insere un assessment minimal respectant les NOT NULL (`id`, `siren`,
    /// `company_name`) avec le `report_token` fourni. Renvoie le resultat brut
    /// pour permettre au test d'inspecter `Ok`/`Err` (cas d'unicite).
    async fn insert_assessment(
        pool: &PgPool,
        id: &str,
        report_token: Option<&str>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query("INSERT INTO assessment (id, siren, company_name, report_token) VALUES ($1, $2, $3, $4)")
            .bind(id)
            .bind("123456789")
            .bind("Acme")
            .bind(report_token)
            .execute(pool)
            .await
    }

    /// Monte un `AppState` de test branche sur une base ephemere avec l'assessment
    /// de reference `a1` deja seede (pre-requis FOREIGN KEY de `campaign`).
    async fn state_de_test() -> AppState {
        super::app_state(
            isolated_pool_with_assessment().await,
            Arc::new(StubProvider::new()),
        )
    }

    // ----------------------------------------------------------------------
    // Test 1 : structure de migration (AC #6)
    // ----------------------------------------------------------------------

    /// Verifie que `sqlx::migrate!` materialise le schema attendu sous Postgres :
    /// les 4 tables, les types/nullabilites des colonnes cles, l'unicite de
    /// `report_token` (le point chaud du portage) et les CHECK.
    #[tokio::test]
    async fn migration_schema_types_unicite_et_checks() {
        let pool = isolated_pool().await;

        // 1. Les 4 tables du domaine sont presentes dans le schema public.
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT table_name FROM information_schema.tables \
             WHERE table_schema = 'public' ORDER BY table_name",
        )
        .fetch_all(&pool)
        .await
        .expect("lecture de information_schema.tables");
        for attendue in ["assessment", "campaign", "extended_response", "invitation"] {
            assert!(
                tables.iter().any(|t| t == attendue),
                "table '{attendue}' absente du schema migre, tables vues : {tables:?}"
            );
        }

        // 2. Types et nullabilites des colonnes cles, lus depuis le catalogue.
        // (data_type, is_nullable) attendus pour chaque (table, colonne).
        let cas = [
            ("assessment", "consent_recontact", "boolean", "NO"),
            (
                "assessment",
                "created_at",
                "timestamp with time zone",
                "YES",
            ),
            (
                "assessment",
                "report_token_expires_at",
                "timestamp with time zone",
                "YES",
            ),
            (
                "assessment",
                "completed_at",
                "timestamp with time zone",
                "YES",
            ),
            ("assessment", "siren", "text", "NO"),
            ("assessment", "company_name", "text", "NO"),
            // bigserial se materialise en bigint (+ sequence par defaut).
            ("invitation", "ord", "bigint", "NO"),
            ("campaign", "opened_at", "timestamp with time zone", "NO"),
        ];
        for (table, colonne, type_attendu, nullable_attendu) in cas {
            let row: Option<(String, String)> = sqlx::query_as(
                "SELECT data_type, is_nullable FROM information_schema.columns \
                 WHERE table_schema = 'public' AND table_name = $1 AND column_name = $2",
            )
            .bind(table)
            .bind(colonne)
            .fetch_optional(&pool)
            .await
            .expect("lecture de information_schema.columns");

            let (data_type, is_nullable) =
                row.unwrap_or_else(|| panic!("colonne {table}.{colonne} absente"));
            assert_eq!(
                data_type, type_attendu,
                "type inattendu pour {table}.{colonne}"
            );
            assert_eq!(
                is_nullable, nullable_attendu,
                "nullabilite inattendue pour {table}.{colonne}"
            );
        }

        // 3. Unicite de report_token (AC #6, le vrai piege du portage).
        // Deux NULL doivent coexister : Postgres, comme SQLite, n'applique pas
        // l'unicite aux valeurs NULL dans un index unique.
        insert_assessment(&pool, "n1", None)
            .await
            .expect("premier assessment a report_token NULL accepte");
        insert_assessment(&pool, "n2", None)
            .await
            .expect("second assessment a report_token NULL accepte (NULL non contraints)");

        // Deux report_token NON NULL identiques doivent etre refuses par
        // idx_assessment_report_token (violation d'unicite, SQLSTATE 23505).
        insert_assessment(&pool, "t1", Some("token-partage"))
            .await
            .expect("premier assessment avec token unique accepte");
        let collision = insert_assessment(&pool, "t2", Some("token-partage")).await;
        let err = collision.expect_err("la collision de report_token doit etre refusee");
        assert_eq!(
            err.as_database_error().and_then(|d| d.code()).as_deref(),
            Some("23505"),
            "la collision doit etre une violation d'unicite Postgres (23505), vu : {err}"
        );

        // 4. CHECK report_token_locale IN ('fr','en') : 'fr' et 'en' passent,
        // 'de' (hors liste) est refuse.
        for locale_ok in ["fr", "en"] {
            sqlx::query(
                "INSERT INTO assessment (id, siren, company_name, report_token_locale) \
                 VALUES ($1, '123456789', 'Acme', $2)",
            )
            .bind(format!("loc-{locale_ok}"))
            .bind(locale_ok)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("locale '{locale_ok}' doit passer le CHECK : {e}"));
        }
        let locale_ko = sqlx::query(
            "INSERT INTO assessment (id, siren, company_name, report_token_locale) \
             VALUES ('loc-de', '123456789', 'Acme', 'de')",
        )
        .execute(&pool)
        .await;
        assert_eq!(
            locale_ko
                .expect_err("locale 'de' hors liste doit echouer")
                .as_database_error()
                .and_then(|d| d.code())
                .as_deref(),
            Some("23514"),
            "le rejet de la locale 'de' doit etre une violation de CHECK (23514)"
        );

        // CHECK supplementaire : campaign.state hors des 4 etats autorises.
        // On seede d'abord l'assessment parent (FOREIGN KEY active sous Postgres).
        sqlx::query(
            "INSERT INTO assessment (id, siren, company_name) VALUES ('a-state', '123456789', 'Acme')",
        )
        .execute(&pool)
        .await
        .expect("assessment parent pour le test de CHECK state");
        let state_ko = sqlx::query(
            "INSERT INTO campaign (id, assessment_id, siren, opened_at, state) \
             VALUES ('c-bad', 'a-state', '123456789', now(), 'archived')",
        )
        .execute(&pool)
        .await;
        assert_eq!(
            state_ko
                .expect_err("state 'archived' hors liste doit echouer")
                .as_database_error()
                .and_then(|d| d.code())
                .as_deref(),
            Some("23514"),
            "le rejet de campaign.state invalide doit etre une violation de CHECK (23514)"
        );
    }

    // ----------------------------------------------------------------------
    // Test 2 : aller-retour timestamptz + bornes de purge/cloture (AC #4, #5)
    // ----------------------------------------------------------------------

    /// Prouve que les dates transitent en binaire `timestamptz` sans passer par
    /// TEXT/RFC3339, et que les bornes temporelles de purge (J+30) et de cloture
    /// (J+7) tombent du bon cote a la seconde pres.
    #[tokio::test]
    async fn timestamptz_roundtrip_et_bornes_purge_cloture() {
        let pool = isolated_pool_with_assessment().await;

        // -- Aller-retour timestamptz --------------------------------------
        // On choisit un instant precis (microsecondes non nulles) pour eprouver
        // la transmission binaire. timestamptz a une resolution a la microseconde ;
        // un Utc::now() Rust est a la nanoseconde, donc on tronque a la microseconde
        // avant ecriture pour comparer une egalite exacte attendue.
        let ecrit: DateTime<Utc> = Utc
            .with_ymd_and_hms(2026, 6, 2, 13, 45, 7)
            .single()
            .expect("instant de test valide")
            + Duration::microseconds(123_456);

        sqlx::query("UPDATE assessment SET completed_at = $1 WHERE id = 'a1'")
            .bind(ecrit)
            .execute(&pool)
            .await
            .expect("ecriture de completed_at");

        let relu: DateTime<Utc> =
            sqlx::query_scalar("SELECT completed_at FROM assessment WHERE id = 'a1'")
                .fetch_one(&pool)
                .await
                .expect("relecture de completed_at");

        // Egalite a la microseconde pres : aucune perte de format ni decalage de
        // fuseau (la valeur revient identique, signe d'un transit binaire).
        let ecart = (relu - ecrit).num_microseconds().unwrap_or(i64::MAX).abs();
        assert!(
            ecart <= 1,
            "aller-retour timestamptz : ecart {ecart} us (attendu <= 1), ecrit={ecrit}, relu={relu}"
        );

        // -- Borne de purge RGPD a J+30 (AC #4) ----------------------------
        // Constante de reference : RETENTION_DAYS = 30 dans src/extended/purge.rs.
        // purge::purge_expired purge les campagnes report_sent dont
        // report_sent_at < now - 30 jours (borne STRICTE <). On teste donc :
        //   - report_sent_at = now - 30j PILE      => non purgee (borne exclue)
        //   - report_sent_at = now - 30j - 1s      => purgee (au dela du seuil)
        let state = state_de_test().await;
        let now = Utc::now().trunc_subsecs(0);

        // Campagne pile au seuil (J+30 a la seconde pres) : ne doit PAS etre purgee.
        let pile = campagne_report_sent(&state, now - Duration::days(30)).await;
        // Campagne une seconde au dela du seuil : doit etre purgee.
        let au_dela =
            campagne_report_sent(&state, now - Duration::days(30) - Duration::seconds(1)).await;

        let purgees = purge::purge_expired(&state, now)
            .await
            .expect("purge_expired");
        assert_eq!(
            purgees, 1,
            "seule la campagne 1s au dela du seuil J+30 doit etre purgee"
        );

        let etat_pile = campaign::find_by_id(&state.db, &pile)
            .await
            .unwrap()
            .expect("campagne pile presente");
        assert_eq!(
            etat_pile.state,
            CampaignState::ReportSent,
            "report_sent_at pile a J+30 (borne stricte <) ne doit pas etre purge"
        );

        let etat_au_dela = campaign::find_by_id(&state.db, &au_dela)
            .await
            .unwrap()
            .expect("campagne au dela presente");
        assert_eq!(
            etat_au_dela.state,
            CampaignState::Purged,
            "report_sent_at a J+30 + 1s doit etre purge"
        );

        // -- Borne de cloture par delai a J+7 (AC #5) ----------------------
        // Constante de reference : CAMPAIGN_WINDOW_DAYS = 7 dans
        // src/extended/trigger.rs ; deadline = opened_at + 7 jours, borne
        // INCLUSIVE (now >= deadline). On reutilise trigger::should_close (la
        // fonction de selection de cloture par delai) a la seconde pres, ce que
        // les tests existants ne couvrent qu'a la granularite du jour.
        let opened = Utc::now().trunc_subsecs(0);
        let campagne = campagne_template(opened);

        // 1 seconde avant l'echeance : pas encore close (0 reponse).
        let avant = opened + Duration::days(7) - Duration::seconds(1);
        assert!(
            !trigger::should_close(&campagne, 0, avant),
            "1s avant J+7 et 0 reponse : la campagne ne doit pas clore"
        );
        // Exactement a l'echeance (J+7 a la seconde pres) : borne inclusive, clot.
        let pile_j7 = opened + Duration::days(7);
        assert!(
            trigger::should_close(&campagne, 0, pile_j7),
            "exactement a J+7 (borne inclusive) : la campagne doit clore"
        );
    }

    /// Construit une `Campaign` ouverte en memoire (sans DB) pour exercer la
    /// fonction pure `trigger::should_close`.
    fn campagne_template(opened_at: DateTime<Utc>) -> Campaign {
        Campaign {
            id: "c-borne".to_string(),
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

    /// Cree une campagne `report_sent` avec le `report_sent_at` voulu et une
    /// reponse agregee, pour eprouver la borne de purge cote base.
    async fn campagne_report_sent(state: &AppState, report_sent_at: DateTime<Utc>) -> String {
        super::seed_campaign_report_sent(&state.db, report_sent_at).await
    }
}
