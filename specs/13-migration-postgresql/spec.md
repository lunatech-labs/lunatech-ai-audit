# Spec : Migration de la base SQLite vers PostgreSQL

**ID** : 13-migration-postgresql
**Auteur** : Nicolas
**Date** : 2026-06-02
**Statut** : draft

## Contexte

L'application stocke aujourd'hui toutes ses donnees dans SQLite. La connexion passe par `DATABASE_URL=sqlite://...`, le pool est un `SqlitePool`, et les migrations sous `migrations/` sont ecrites en syntaxe SQLite. Ce choix etait assume comme provisoire : la note d'architecture le presentait comme "zero ops, suffisant pour un free tier, migration vers Postgres triviale si besoin".

Le besoin arrive maintenant. La cible de deploiement est Clever Cloud. Son systeme de fichiers est ephemere : il est reinitialise a chaque redeploiement. Un fichier SQLite local y serait efface a chaque mise en production, et toutes les donnees d'audit seraient perdues. Pour avoir une persistance reelle, on passe sur un addon PostgreSQL manage par Clever Cloud.

Qui en a besoin : l'equipe Lunatech qui veut mettre l'outil en ligne pour ses clients sans perdre les audits a chaque deploiement.

## Probleme

SQLite ne survit pas a un environnement a stockage ephemere. Tant que la base est un fichier local, chaque redeploiement Clever Cloud remet l'application a zero. On ne peut donc pas exploiter l'outil en production de maniere fiable.

A cela s'ajoute une dette : le code et les migrations sont aujourd'hui couples a SQLite. Un portage incomplet (par exemple garder deux backends en parallele) exposerait au piege classique des placeholders SQL differents entre SQLite et Postgres, source de bugs silencieux.

## Solution proposee

On adopte PostgreSQL comme base de donnees unique, partout : developpement, test et production. On ne conserve pas SQLite. L'application accepte une URL `postgres://...`, applique ses migrations au demarrage et sert le trafic comme avant. Aucune fonctionnalite visible ne change pour l'utilisateur final.

Pour que l'experience developpeur reste simple :

- Un fichier `docker-compose.yml` a la racine fournit un PostgreSQL local. Apres un `docker compose up`, un `cargo run` fonctionne directement.
- La suite de tests tourne contre un vrai PostgreSQL jetable, demarre dans Docker pour la duree des tests, avec isolation entre tests pour qu'ils ne se polluent pas.
- Aucune donnee de demonstration n'arrive en production : le seed de demo devient strictement reserve au developpement.

Le portage est un transfert un pour un du schema et des acces existants vers Postgres. On ne refond pas le modele de donnees.

## User stories

1. En tant qu'**operateur Lunatech**, je veux que l'application persiste ses donnees dans un PostgreSQL manage, pour qu'un redeploiement Clever Cloud ne perde aucun audit.
2. En tant que **product engineer**, je veux qu'un `docker compose up` suivi d'un `cargo run` fonctionne, pour developper en local sans installer PostgreSQL a la main.
3. En tant que **product engineer**, je veux que la suite de tests tourne contre un vrai PostgreSQL isole par test, pour avoir confiance que le comportement en production est fidele aux tests.
4. En tant qu'**utilisateur final**, je veux que tous les parcours existants continuent de fonctionner a l'identique, pour ne percevoir aucune regression.
5. En tant que **responsable du deploiement**, je veux qu'aucune donnee de demonstration ne soit inseree en production, pour ne pas polluer la base avec un audit factice.
6. En tant que **nouveau contributeur**, je veux un README et un `.env.example` a jour, pour configurer mon environnement sans tatonner.

## Acceptance criteria

1. Quand `DATABASE_URL` vaut une URL `postgres://...`, l'application demarre, applique les migrations PostgreSQL et repond au trafic HTTP.
2. Quand `DATABASE_URL` vaut une URL `sqlite://...`, l'application ne supporte plus ce mode : SQLite n'est plus un backend valide.
3. Tous les parcours existants fonctionnent a l'identique, sans regression observable :
   - audit solo (creation, enrichissement, questionnaire, scoring, page resultats) ;
   - generation du rapport PDF ;
   - audit etendu multi-repondants (campagne, invitations, consensus, heatmap, rapport etendu) ;
   - scheduler de cloture de campagne et de purge RGPD a J+30 ;
   - tokens de partage de rapport (audit solo et campagne).
4. Les colonnes de date deviennent des `timestamptz` cote base, et le code lit et ecrit ces dates correctement. Sont concernees au minimum : `created_at`, `completed_at`, et toutes les dates de l'audit etendu (ouverture, cloture, envoi de rapport, purge, expiration de token).
5. Les comparaisons de delai du scheduler et de la purge a J+30 restent justes apres le passage en `timestamptz`.
6. Les contraintes du schema sont preservees en PostgreSQL : contraintes d'etat de campagne, unicite du token de rapport, et index existants.
7. La suite de tests passe contre un PostgreSQL reel demarre dans Docker, avec isolation entre tests : un test ne voit pas les donnees ecrites par un autre.
8. La suite de tests demarre le conteneur PostgreSQL une fois pour l'ensemble de la suite, pas une fois par test.
9. Apres `docker compose up` a la racine, un `cargo run` se connecte au PostgreSQL local, applique les migrations et sert l'application, en suivant les etapes du README.
10. Aucune donnee de demonstration n'est presente apres deploiement en production : le seed de demo est sorti des migrations de schema et n'est declenchable qu'en developpement, derriere une commande ou un drapeau dedie.
11. Le `.env.example`, le README (section deploiement) et la documentation associee sont a jour : URL PostgreSQL, usage de `docker-compose`, et mention de l'addon PostgreSQL Clever Cloud.

## Hors scope

- Le deploiement effectif sur Clever Cloud : creation de l'application, provisionnement de l'addon PostgreSQL, configuration des variables d'environnement de la plateforme. Ce sont des operations d'ops, hors code.
- Toute optimisation de schema ou refonte du modele de donnees au-dela du portage un pour un SQLite vers PostgreSQL.
- Le passage en multi-instances : le scheduler reste mono-instance, inchange par cette spec.
- La migration de donnees existantes : il n'y a pas de base SQLite de production a transferer, on part d'une base vide.

## Risques et questions ouvertes

- **Risque** : Docker peut etre absent en CI ou sur certaines machines de developpement, voire dans des environnements sandbox. La suite de tests qui depend de `testcontainers` ne pourra pas tourner la-bas. | Mitigation : a documenter explicitement et a trancher en phase plan (par exemple condition de skip clair, ou prerequis Docker affiche).
- **Question** : strategie d'isolation des tests, schema par test, transaction par test avec rollback, ou base par test. | Decision attendue : a arbitrer en phase plan, en pesant l'isolation contre la duree totale de la suite (environ 644 tests aujourd'hui).
- **Risque** : SQLite est laxiste sur le typage, PostgreSQL est strict. Le portage peut reveler des bugs latents, par exemple des booleens stockes en entier ou des dates stockees en texte. | Mitigation : verifier explicitement les colonnes booleennes et de date pendant le portage.
- **Question** : ampleur du portage des placeholders. Le code compte environ 83 appels `sqlx::query` repartis dans 16 fichiers, tous en placeholders SQLite `?`, a porter en `$1, $2, ...` PostgreSQL. Et `AppState.db` passe de `SqlitePool` a `PgPool`, avec un effet de bord sur ces memes fichiers. | Decision attendue : ordonnancement et decoupage en taches en phase plan.
- **Risque** : interaction inattendue avec les tests de rendu Typst (verrou serialise `serial(typst)`) et le timeout PDF configurable d'une spec recente. | Mitigation : verifier qu'aucune interaction n'apparait avec le nouveau backend.

## References

- `CLAUDE.md` : stack technique, conventions, regles d'or.
- `specs/00-foundations/ARCHITECTURE.md` : modele de donnees, table `assessment`, note sur le choix SQLite et la migration vers Postgres.
- `specs/templates/spec.md` : format de cette spec.
- Etat du code a migrer : `src/main.rs` (fonction d'init de base et `AppState`), `migrations/` (6 migrations en syntaxe SQLite, dont les seeds de demo `0002` et `0004`), `Cargo.toml` (feature `sqlx` `sqlite`).
- Memoire projet : spec 02 (scheduler mono-instance, purge RGPD J+30), spec 12 (desambiguisation).

## Suite

Pour passer a la phase suivante, lancer `/plan` dans Claude Code.
