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
