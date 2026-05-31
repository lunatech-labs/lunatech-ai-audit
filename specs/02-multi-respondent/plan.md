# Plan : Audit étendu multi-répondants

**Spec** : `specs/02-multi-respondent/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Vue d'ensemble

> **Alignement 2026-05-31 (avant implémentation).** La spec 03 est désormais implémentée et mergée : ce plan ne fait plus d'hypothèse sur l'email, le token, l'i18n, `completed_at` ou la route `/rapport/:token`. Ajustements actés (détaillés dans `tasks.md`, section Alignement) : (1) l'email **AJOUTE** `SmtpProvider` (lettre) à côté de `ResendProvider` et `StubProvider` derrière le trait commun, `EMAIL_PROVIDER` valant `resend|smtp|stub` ; on ne retire pas Resend. (2) Q11 "principal obstacle" est d'abord **implémentée côté solo** (tâche T-02-00) car elle était spécifiée mais absente du code, avant réemploi dans le questionnaire invité. (3) Migration séquentielle **`0005_add_extended_audit.sql`**. (4) Le plan d'action ajusté réutilise la logique ACTUELLE de `recommendations()` (paliers faible/moyen/fort sur le score DECLARE, action de stade), pondérée vers les zones de friction. (5) L'affichage EN étant désactivé (rendu épinglé FR), le rapport étendu et les emails d'invitation sont rendus FR pour l'instant (traductions EN gardées, non affichées). (6) Les échecs d'envoi réutilisent `AppError::EmailSend` (pas de `SmtpSend`). (7) Vérification par tests uniquement (le serveur ne peut pas tourner dans l'environnement courant : restriction socket).

> **Raffinements ergonomiques post-implémentation 2026-05-31.** Trois ajouts pour rendre l'audit étendu testable et compréhensible sans serveur email réel : (a) la page de suivi `/campaign/:id/tracking` liste les liens d'invitation à partager soi-même (`invitation::list_by_campaign`), filtrés sur les tokens encore vivants, sans état "a répondu" par personne (anonymat préservé) ; (b) le `StubProvider` logge désormais destinataire, objet et corps texte au niveau `info` pour récupérer les liens depuis la console en dev (le stub ne tourne jamais en prod) ; (c) la page de résultats solo explique l'audit étendu avant le bouton d'accès. Aucun changement de modèle de données ni de migration.

> **Passe UI et accents FR 2026-05-31.** Toutes les classes des templates du parcours étendu (propose, compose, invitee, thanks, tracking), de l'encart d'appel `extend-invite` des résultats, des cases à cocher du questionnaire (`.checkbox-group`) et des pages d'erreur de rapport (`.public-report-error`) ont reçu leurs règles dans `static/css/styles.css` (elles tombaient sur le rendu brut du navigateur). Boutons `.btn-primary` / `.btn-secondary` ajoutés. Cache-busting `?v=N` sur la feuille de style (`base.html` et pages d'erreur autonomes). Toutes les chaînes FR de ce parcours, des libellés Rust rendus sur la page de suivi (`role_label`, `state_label`) et de l'email d'invitation FR ont été accentuées pour s'aligner sur le reste de l'app (le français utilise les accents corrects). Le PDF Typst reste uniformément sans accent (choix à trancher séparément). Un agent `ux-designer` (`.claude/agents/ux-designer.md`) a été ajouté pour les futures passes UI.

L'audit étendu se greffe sur un audit solo déjà terminé (table `assessment`). Le commanditaire lance une campagne d'invitation, saisit son email et invite de 3 à 8 collègues avec un rôle attendu pour chacun. Chaque invité reçoit un lien anonyme non devinable et répond à un questionnaire raccourci de 6 questions, dérivé d'un sous-ensemble figé du questionnaire solo (focus Culture, Talent, Stratégie). Quand au moins 3 invités ont répondu OU 7 jours se sont écoulés, un rapport étendu est généré et envoyé au commanditaire. Ce rapport reprend le pipeline PDF de la spec 03 et ajoute des sections de consensus, une carte de chaleur 6 dimensions par 4 profils, le top 3 des zones de friction, des verbatims anonymisés et un plan d'action ajusté.

Le design respecte trois principes du projet : zéro friction (pas de compte), graceful degradation (l'envoi email ne bloque jamais le parcours), et zéro ops (SQLite, pas de file de messages externe). La conformité RGPD est traitée par une purge stricte des données nominatives (emails, UUID d'invitation) 30 jours après l'envoi du rapport.

Trois décisions structurantes diffèrent ou complètent la spec 03 :

1. **Email SMTP provider-agnostic via `lettre`** (contrainte produit), AJOUTÉ comme impl `SmtpProvider` derrière le même trait `EmailProvider`, **à côté** de `ResendProvider` et `StubProvider` (décision d'alignement 2026-05-31 : on ne retire pas Resend, déjà implémenté en spec 03 ; `EMAIL_PROVIDER` sélectionne `resend|smtp|stub`). Voir la section "Décisions techniques".
2. **Déclenchement différé du rapport** par une tâche périodique Tokio interne légère qui scanne une colonne d'échéance en base, sans crate de scheduling lourd.
3. **Réutilisation du pipeline PDF de la spec 03** comme socle, étendu par des sections additionnelles, sans dupliquer le moteur Typst.

## Architecture

On ajoute un module `src/extended/` qui porte toute la logique multi-répondants (campagne, invitations, agrégation, consensus, déclencheur), un module `src/scheduler/` pour la tâche périodique, on étend `src/report/` avec les sections additionnelles, et on réutilise/adapte le module `src/email/` planifié en spec 03 en y branchant l'envoi SMTP.

```
src/
├── main.rs                         (modifié : lance le scheduler au démarrage)
├── config.rs                       (modifié : clés SMTP + fenêtre campagne)
├── error.rs                        (modifié : nouvelles variantes AppError)
├── extended/
│   ├── mod.rs                      (nouveau : API publique du module étendu)
│   ├── campaign.rs                 (nouveau : Campaign, états, création depuis un audit solo)
│   ├── invitation.rs              (nouveau : Invitation, génération UUID, rôle attendu)
│   ├── response.rs                 (nouveau : ExtendedResponse, rattachée au rôle uniquement)
│   ├── questionnaire.rs            (nouveau : sous-ensemble figé V2 du questionnaire solo)
│   ├── consensus.rs                (nouveau : écart-type, heatmap, friction, sample size)
│   ├── verbatim.rs                 (nouveau : extraction et anonymisation des champs libres)
│   ├── trigger.rs                  (nouveau : règle 3 réponses OU 7 jours, transition d'état)
│   ├── purge.rs                    (nouveau : purge RGPD emails + UUID a J+30)
│   └── antiabuse.rs                (nouveau : 1 audit étendu gratuit par SIREN / 6 mois)
├── scheduler/
│   └── mod.rs                      (nouveau : boucle tokio::interval, scan des échéances)
├── report/
│   ├── extended_data.rs            (nouveau : ExtendedReportData, assemblage)
│   ├── extended_charts.rs          (nouveau : SVG heatmap 6x4 via plotters)
│   └── pdf.rs                      (modifié : render_extended_pdf reutilise le World Typst)
├── email/
│   ├── mod.rs                      (réutilise spec 03 : send_report_link + send_invitation)
│   └── provider.rs                 (modifié : SmtpProvider lettre remplace ResendProvider)
└── routes/
    ├── mod.rs                      (modifié : nouvelles routes)
    └── extended.rs                 (nouveau : tous les handlers de l'audit étendu)

migrations/
└── 2026XXXXXX_add_extended_audit.sql   (nouveau : campaign, invitation, extended_response)

templates/
├── extended/
│   ├── fr/
│   │   ├── propose.html            (proposition post-solo)
│   │   ├── compose.html            (saisie email + 3 a 8 invitations)
│   │   ├── invitee.html            (questionnaire invite, une page)
│   │   ├── thanks.html             (merci invite)
│   │   └── tracking.html           (page de suivi statique commanditaire)
│   └── en/
│       └── (memes fichiers en anglais)
├── report/
│   ├── theme.typ                   (reutilise : theme Editorial ivoire/bordeaux, jetons + helpers)
│   ├── components.typ              (reutilise : composants de mise en page)
│   └── sections/
│       ├── cover.typ              (reutilise : couverture spec 10)
│       ├── data_provenance.typ    (reutilise : provenance spec 06)
│       ├── consensus.typ          (nouveau : score de consensus + ecart-type, jetons actuels)
│       ├── heatmap.typ            (nouveau : carte de chaleur 6x4, palette claire bordeaux)
│       ├── friction.typ           (nouveau : top 3 zones de friction, jetons actuels)
│       └── verbatims.typ          (nouveau : citations anonymisees, jetons actuels)
└── email/
    ├── fr/
    │   ├── invitation.html.askama  (nouveau : email d'invitation FR)
    │   └── invitation.txt.askama
    └── en/
        ├── invitation.html.askama
        └── invitation.txt.askama

locales/
├── fr.toml                         (modifié : section [extended])
└── en.toml                         (modifié : section [extended])
```

Note d'alignement : les modules `i18n/`, `email/`, `report/token.rs` et la stratégie de session sont posés par le plan de la spec 03. L'audit étendu en hérite et n'en redéfinit pas la mécanique. Le seul point où on touche au plan 03 est le `provider.rs` du module email, pour des raisons SMTP détaillées plus bas.

### Sous-modules en détail

- `extended::campaign` expose `Campaign`, l'enum `CampaignState`, et `create_from_assessment(db, assessment_id, commissioner_email, locale) -> AppResult<Campaign>`. La création vérifie l'anti-abus (1 campagne par SIREN / 6 mois) avant toute insertion.
- `extended::invitation` génère un `invitation_token` UUID v4 (non devinable, conforme AC #3) et stocke le rôle attendu. Expose `create_batch(db, campaign_id, invites: &[(Email, Role)]) -> AppResult<Vec<Invitation>>` qui borne le lot entre 3 et 8.
- `extended::response` enregistre les réponses d'un invité rattachées au `role` uniquement, jamais à l'email ni au token après agrégation. Le token sert à empêcher la double soumission pendant la campagne (flag `responded_at`), pas à tracer la personne.
- `extended::questionnaire` expose la liste figée des 6 questions invité (`InviteeQuestion`), dérivée par sous-ensemble du questionnaire solo. Voir la section dédiée "Questionnaire invité raccourci".
- `extended::consensus` calcule l'écart-type par dimension entre répondants, la matrice heatmap 6 dimensions par 4 profils, le top 3 des frictions COMEX vs terrain, et le warning sample size faible. Fonctions pures, pas d'I/O. Cite `SCORING.md`.
- `extended::verbatim` extrait 3 à 6 citations des champs texte libres et les anonymise (suppression des marqueurs nominatifs evidents, association au rôle seulement). Pas de NLP, simple selection (hors scope spec : NLP avance reporte V3).
- `extended::trigger` porte la fonction pure `should_close(responses_by_role, opened_at, now) -> bool` (3 reponses OU 7 jours) et la transition d'état de la campagne. Aucune dependance temps systeme dans la fonction pure (le `now` est injecte) pour rester testable.
- `extended::purge` implemente la purge RGPD : `purge_due(db, now) -> AppResult<u64>` efface les emails commanditaire et invite ainsi que les `invitation_token` des campagnes dont `report_sent_at < now - 30 jours`, tout en conservant les réponses agrégées par rôle et les scores de consensus.
- `extended::antiabuse` expose `can_create_extended(db, siren, now) -> AppResult<bool>` qui regarde s'il existe une campagne pour ce SIREN dans les 6 derniers mois.
- `scheduler` lance une boucle `tokio::time::interval` qui appelle `trigger` (clôture des campagnes dues) puis `purge` (RGPD) à intervalle régulier. Voir "Déclenchement à 7 jours OU 3 réponses".

## Modèle de données

Trois tables nouvelles. On rattache la campagne à l'audit solo existant (`assessment.id`). Aucune donnée nominative invité n'est portée par les réponses : `extended_response` ne référence que `campaign_id` et `role`.

### Choix de stockage

| Option | Avantages | Inconvénients | Verdict |
|---|---|---|---|
| Tables séparées `campaign` / `invitation` / `extended_response` | Séparation claire du cycle de vie, purge ciblée par UPDATE/DELETE, réponses dissociables des invitations pour le RGPD | Trois tables et deux jointures | **Retenu** |
| Tout en JSON dans une colonne de `assessment` | Une seule table | Purge fine impossible, requêtes d'agrégation pénibles, pas d'index | Écarté |
| Une table unique `extended_entry` polymorphe | Moins de DDL | Colonnes nullables partout, modèle confus | Écarté |

Retenu : trois tables. La dissociation `invitation` (porte l'email et le token, données nominatives) versus `extended_response` (porte uniquement `role` et les réponses) est la clé du RGPD : la purge efface les lignes nominatives sans toucher aux réponses agrégées.

### Migration SQL

Fichier `migrations/2026XXXXXX_add_extended_audit.sql` :

```sql
CREATE TABLE campaign (
    id                   TEXT PRIMARY KEY,          -- UUID v4
    assessment_id        TEXT NOT NULL,             -- audit solo d'origine
    siren                TEXT NOT NULL,             -- denormalise pour l'anti-abus
    commissioner_email   TEXT,                      -- purge a J+30 (mis a NULL)
    locale               TEXT NOT NULL DEFAULT 'fr' CHECK (locale IN ('fr','en')),
    state                TEXT NOT NULL DEFAULT 'open'
                         CHECK (state IN ('open','closed','report_sent','purged')),
    opened_at            DATETIME NOT NULL,
    closed_at            DATETIME,
    report_sent_at       DATETIME,                  -- ancre de la purge RGPD
    purged_at            DATETIME,
    FOREIGN KEY (assessment_id) REFERENCES assessment(id)
);

CREATE INDEX idx_campaign_assessment ON campaign(assessment_id);
CREATE INDEX idx_campaign_siren_opened ON campaign(siren, opened_at);
-- Echeances a scanner par le scheduler : campagnes ouvertes a clore,
-- et campagnes a purger.
CREATE INDEX idx_campaign_state_opened ON campaign(state, opened_at);
CREATE INDEX idx_campaign_state_sent ON campaign(state, report_sent_at);

CREATE TABLE invitation (
    id                TEXT PRIMARY KEY,             -- UUID v4
    campaign_id       TEXT NOT NULL,
    token             TEXT NOT NULL,                -- UUID v4 non devinable, purge a J+30
    expected_role     TEXT NOT NULL
                      CHECK (expected_role IN ('decideur','manager','technique','operationnel')),
    invitee_email     TEXT,                         -- purge a J+30 (mis a NULL)
    responded_at      DATETIME,                     -- anti double-soumission
    FOREIGN KEY (campaign_id) REFERENCES campaign(id)
);

CREATE UNIQUE INDEX idx_invitation_token ON invitation(token);
CREATE INDEX idx_invitation_campaign ON invitation(campaign_id);

CREATE TABLE extended_response (
    id            TEXT PRIMARY KEY,                 -- UUID v4
    campaign_id   TEXT NOT NULL,
    role          TEXT NOT NULL
                  CHECK (role IN ('decideur','manager','technique','operationnel')),
    answers       TEXT NOT NULL,                    -- JSON des 6 reponses
    free_text     TEXT,                             -- champ libre pour verbatim
    submitted_at  DATETIME NOT NULL,
    -- Aucune reference a invitation_id ni a un token : dissociation RGPD.
    FOREIGN KEY (campaign_id) REFERENCES campaign(id)
);

CREATE INDEX idx_response_campaign_role ON extended_response(campaign_id, role);
```

Décision RGPD structurelle : `extended_response` ne porte volontairement **aucune** colonne référençant `invitation` ou un token. Une réponse n'est liée qu'à `campaign_id` et `role`. Conséquence : dès la soumission, la réponse est déjà anonymisée par construction, et la purge des emails/UUID dans `invitation` n'a aucun impact sur l'exploitabilité du rapport. Le `responded_at` de `invitation` permet seulement de compter les répondants par rôle pendant la campagne et de bloquer la double soumission.

### Structs Rust

```rust
/// Campagne d'invitation rattachee a un audit solo.
pub struct Campaign {
    pub id: String,
    pub assessment_id: String,
    pub siren: String,
    pub commissioner_email: Option<String>, // None apres purge
    pub locale: Locale,                      // reutilise i18n de la spec 03
    pub state: CampaignState,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub report_sent_at: Option<DateTime<Utc>>,
    pub purged_at: Option<DateTime<Utc>>,
}

/// Cycle de vie d'une campagne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignState {
    Open,        // invitations envoyees, en attente de reponses
    Closed,      // critere de cloture atteint, rapport a generer
    ReportSent,  // rapport genere et envoye au commanditaire
    Purged,      // donnees nominatives effacees (J+30)
}

/// Invitation nominative. Donnees effacees a J+30.
pub struct Invitation {
    pub id: String,
    pub campaign_id: String,
    pub token: String,            // UUID v4, non devinable
    pub expected_role: Role,
    pub invitee_email: Option<String>, // None apres purge
    pub responded_at: Option<DateTime<Utc>>,
}

/// Profil d'un repondant. Seule donnee conservee apres agregation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Decideur,      // COMEX, dirigeant
    Manager,       // management intermediaire
    Technique,     // DSI, data, ingenierie
    Operationnel,  // metier terrain
}

/// Reponse d'un invite, anonyme par construction (rattachee au role).
pub struct ExtendedResponse {
    pub id: String,
    pub campaign_id: String,
    pub role: Role,
    pub answers: serde_json::Value,  // 6 reponses
    pub free_text: Option<String>,
    pub submitted_at: DateTime<Utc>,
}
```

## API surface

Routes bilingues (langue résolue via la session côté serveur, mécanisme i18n de la spec 03, URLs inchangées). Les liens invités sont anonymes et portent le token UUID.

| Méthode | Path | Description |
|---|---|---|
| GET | `/audit/:id/extend` | Page de proposition "Audit étendu" affichée après le PDF solo. AC #1. |
| GET | `/audit/:id/extend/compose` | Formulaire : email commanditaire + 3 à 8 lignes (email invité + rôle attendu). AC #2. |
| POST | `/audit/:id/extend` | Crée la campagne et les invitations, déclenche l'envoi des emails. Refuse si anti-abus déclenché (409). |
| GET | `/invite/:token` | Questionnaire invité anonyme, une seule page. 404 si token inconnu, 410 si campagne close. AC #3, #4. |
| POST | `/invite/:token` | Soumission des 6 réponses + champ libre. Enregistre `extended_response` par rôle, marque `responded_at`. Refuse la double soumission. |
| GET | `/invite/:token/thanks` | Page de remerciement invité. |
| GET | `/campaign/:id/tracking` | Page de suivi statique : compteur de réponses par rôle, sans réponses individuelles. AC #6. |

Le rapport étendu n'a pas de route de téléchargement direct dédiée en V1 : il est généré par le scheduler et envoyé par email au commanditaire via un lien tokenisé, en réutilisant la route `GET /rapport/:token` de la spec 03. Le token du rapport étendu est généré au moment de l'envoi, comme pour le solo.

Fonctions Rust publiques exposées par `extended` :

```rust
pub fn create_from_assessment(db: &SqlitePool, assessment_id: &str,
    commissioner_email: &str, invites: &[(String, Role)], locale: Locale)
    -> impl Future<Output = AppResult<Campaign>>;

pub fn should_close(responses_by_role: &ResponseCounts,
    opened_at: DateTime<Utc>, now: DateTime<Utc>) -> bool;  // 3 reponses OU 7 jours

pub fn can_create_extended(db: &SqlitePool, siren: &str, now: DateTime<Utc>)
    -> impl Future<Output = AppResult<bool>>;               // 1 / SIREN / 6 mois

pub fn compute_consensus(responses: &[ExtendedResponse]) -> ConsensusReport;

pub fn purge_due(db: &SqlitePool, now: DateTime<Utc>)
    -> impl Future<Output = AppResult<u64>>;                // purge RGPD J+30
```

## Dépendances nouvelles

| Crate | Version | Justification |
|---|---|---|
| `lettre` | 0.11 | Envoi email SMTP standard, provider-agnostic, contrainte imposée par Nicolas. Async via le transport `Tokio1Executor`, TLS via `rustls` (cohérent avec reqwest/sqlx déjà en rustls, pas d'OpenSSL système). Mature, le standard de fait pour l'email en Rust. Features retenues : `tokio1-rustls-tls`, `builder`, `smtp-transport`. On désactive les features par défaut pour éviter de tirer `native-tls`. |

Aucun autre crate. Le scheduling utilise `tokio::time::interval` (déjà dans `tokio` feature `full`), pas de crate de cron. Le calcul d'écart-type est fait à la main (somme, moyenne, variance) sans crate de stats, l'opération est triviale et n'en justifie pas une. L'UUID v4 des tokens utilise `uuid` déjà présent. Le token du rapport étendu réutilise `report::token` de la spec 03.

Note : `lettre` remplace le `ResendProvider` que le plan 03 avait retenu. Le plan 03 listait `lettre` comme "écarté (grosse surface)". Cette décision est explicitement renversée par la contrainte produit de Nicolas, qui exige SMTP provider-agnostic. Voir la section "Décisions techniques".

## Décisions techniques

### Envoi email : SMTP standard via `lettre` (contrainte imposée)

Décision actée par Nicolas : l'envoi se fait en **SMTP standard, provider-agnostic**, configuré par `host`, `port`, `login`, `password`. Pas d'API REST propriétaire (ni Resend, ni Postmark, ni SES SDK).

| Option | Verdict |
|---|---|
| API HTTP Resend via reqwest (plan 03) | **Renversé** par la contrainte produit. Couple le projet à un fournisseur propriétaire. |
| SDK AWS SES | Écarté. Lock-in fournisseur, surface lourde. |
| **SMTP standard via `lettre`** | **Retenu**. Provider-agnostic, l'opérateur branche n'importe quel relais (Lunatech interne, OVH, Scaleway, un SES en mode SMTP, etc.) par simple config. |

Mise en oeuvre :

- Le trait `EmailProvider` de la spec 03 est conservé inchangé (`async fn send(&self, msg: &OutgoingEmail) -> Result<(), EmailError>`). On remplace l'impl `ResendProvider` par `SmtpProvider`, qui détient un `AsyncSmtpTransport<Tokio1Executor>` construit une fois au démarrage et cloné (le transport `lettre` est conçu pour être partagé et pooler les connexions).
- Le `StubProvider` est conservé tel quel pour les tests et le dev sans serveur SMTP.
- L'appel `send` est enveloppé dans `tokio::time::timeout(Duration::from_secs(3))` (règle d'or projet). En cas d'échec ou de timeout, on retourne `EmailError`, tracé en `error!`, sans interrompre le parcours.

Configuration (ajoutée à `AppConfig`, lue depuis l'environnement) :

| Clé | Requis | Exemple | Description |
|---|---|---|---|
| `EMAIL_PROVIDER` | non | `smtp` ou `stub` | Sélecteur. `stub` par défaut en dev et CI. |
| `SMTP_HOST` | requis si `smtp` | `smtp.lunatech.com` | Hôte du relais SMTP. |
| `SMTP_PORT` | non | `587` | Port. Défaut 587 (STARTTLS). 465 pour TLS implicite. |
| `SMTP_LOGIN` | requis si `smtp` | `audit@lunatech.com` | Identifiant SMTP. |
| `SMTP_PASSWORD` | requis si `smtp` | secret | Mot de passe SMTP. Jamais loggé. |
| `EMAIL_FROM` | oui | `Lunatech AI Audit <audit@lunatech.com>` | Expéditeur affiché. |
| `EMAIL_REPLY_TO` | non | `contact@lunatech.com` | Adresse de réponse, fallback sur `EMAIL_FROM`. |

Validation au démarrage : si `EMAIL_PROVIDER=smtp`, alors `SMTP_HOST`, `SMTP_LOGIN`, `SMTP_PASSWORD` et `EMAIL_FROM` sont requis. Échec rapide avec message clair sinon. Le mot de passe n'apparaît jamais dans les logs (champ exclu du `Debug` de `AppConfig` via masquage manuel).

**SPF, DKIM, DMARC restent du ressort du domaine expéditeur** et sont configurés côté DNS, hors code applicatif. L'application ne signe pas elle-même les messages : la signature DKIM et l'alignement DMARC sont assurés par le relais SMTP et la zone DNS du domaine `EMAIL_FROM`. C'est une responsabilité ops à porter en ticket séparé avant la mise en prod. Le plan ne choisit volontairement aucun fournisseur : tout relais conforme convient.

Choix STARTTLS versus TLS implicite : `lettre` expose `AsyncSmtpTransport::relay(host)` (STARTTLS sur 587, recommandé) et `::starttls_relay`. On construit le transport selon `SMTP_PORT` (465 => TLS implicite via `relay` builder en mode `Tls::Wrapper`, sinon STARTTLS). TLS systématiquement actif via `rustls`, jamais d'envoi en clair.

### Déclenchement différé : tâche périodique Tokio interne

Critère de clôture : au moins 3 invités ont répondu OU 7 jours écoulés depuis `opened_at` (AC #7).

| Stratégie | Avantages | Inconvénients | Verdict |
|---|---|---|---|
| Tâche périodique `tokio::interval` scannant les échéances en base | Zéro ops, zéro crate, survit aux redémarrages (l'état est en base), un seul binaire | Latence de clôture bornée par l'intervalle (acceptable, le SLA est de 7 jours) | **Retenu** |
| Crate de cron/scheduler (`tokio-cron-scheduler`, `apalis`) | Expressivité cron | Surface lourde, dépendance d'infra, disproportionné pour deux règles simples | Écarté |
| Déclenchement opportuniste au passage d'une requête | Aucun thread de fond | Ne couvre pas le cas "7 jours et aucune nouvelle requête", non fiable | Écarté |
| File de messages externe (Redis, RabbitMQ) | Robuste à grande échelle | Casse le principe zéro-ops SQLite | Écarté |

Retenu : une **tâche périodique Tokio interne**, lancée par `tokio::spawn` dans `main.rs` au démarrage. Arbitrage : avec SQLite et un seul binaire, l'état des échéances vit déjà en base (colonnes `opened_at`, `state`). Un scan périodique est la solution la plus simple qui couvre les deux cas (3 réponses immédiates et 7 jours sans activité) et survit aux redémarrages, puisque rien n'est en mémoire.

Le check des 3 réponses est aussi évalué **de manière opportuniste** à chaque `POST /invite/:token` (transition immédiate vers `Closed` si le seuil est atteint), ce qui rend la clôture par volume quasi instantanée. Le scan périodique sert alors de filet pour le cas des 7 jours et pour rattraper toute campagne manquée.

```
main.rs (au demarrage)
    └── tokio::spawn(scheduler::run(state.clone()))
            │
            └── loop { tokio::time::interval(15 min).tick().await
                    │
                    ├── SELECT campaigns WHERE state='open'
                    │       AND (reponses >= 3 OU opened_at < now - 7j)
                    │       => UPDATE state='closed'
                    │
                    ├── pour chaque campagne 'closed' :
                    │       genere ExtendedReportData
                    │       render_extended_pdf (spawn_blocking, Typst)
                    │       genere token rapport + persiste
                    │       email::send_extended_report (lettre, timeout 3s)
                    │       UPDATE state='report_sent', report_sent_at=now
                    │
                    └── purge::purge_due(now)   # RGPD J+30
                }
```

Intervalle retenu : 15 minutes. Justification : le SLA produit est de 7 jours, une granularité de 15 minutes est largement suffisante et le scan est trivial (requête indexée sur `state`). On documente l'intervalle comme constante `SCAN_INTERVAL` configurable par env `SCHEDULER_INTERVAL_SECS` (défaut 900) pour faciliter les tests qui veulent un tick rapide.

Garde contre le double traitement : la transition `open -> closed` puis `closed -> report_sent` se fait par `UPDATE ... WHERE state = ?` qui ne touche qu'une fois chaque ligne. Un seul scheduler tourne par binaire (mono-instance V1), donc pas de concurrence inter-process. Si la V2 passe en multi-instance, on ajoutera un `UPDATE ... RETURNING` atomique ou un verrou applicatif, hors scope ici.

### Questionnaire invité raccourci : sous-ensemble figé V2

6 questions maximum, focus Culture, Talent, Stratégie (AC #4). On réutilise les structures du questionnaire solo plutôt que d'inventer un format parallèle.

Sélection figée (V2, non personnalisable, conforme au hors scope spec), dérivée du solo (`QUESTIONNAIRE.md`) :

| # | Source solo | Dimension Cisco | Intitulé court |
|---|---|---|---|
| 1 | Q3 | Stratégie | Stade actuel d'adoption AI perçu |
| 2 | Q4 | Stratégie | Existence d'une roadmap AI à 12 mois |
| 3 | Q7 | Talent | Compétences AI dans l'entreprise |
| 4 | Q9 | Culture | Adoption au quotidien (slider 1 à 5) |
| 5 | Q11 | Transverse | Principal obstacle perçu |
| 6 | (libre) | Culture | Champ texte court : un frein ou un signal, pour les verbatims |

Les 5 premières questions réutilisent les enums de réponse du questionnaire solo (mêmes barèmes, donc scoring directement comparable au solo). La 6e est un champ libre court (160 caractères) qui alimente l'extraction de verbatims.

Implémentation : `extended::questionnaire` expose une constante `INVITEE_QUESTIONS: [InviteeQuestion; 6]` qui référence les identifiants de question solo (`SoloQuestionId`). Le rendu se fait dans un seul template `invitee.html` (formulaire en une page, recommandation de la spec, session unique, pas de sauvegarde intermédiaire). Le scoring d'une réponse invité réutilise `scoring::dimensions` pour rester aligné sur le solo.

### Scoring de consensus

S'appuie sur `SCORING.md` (6 dimensions Cisco, barèmes). On calcule, par dimension présente dans le questionnaire invité :

- **Score moyen** des répondants (sur 100, même échelle que le solo).
- **Écart-type** entre répondants, indicateur de consensus. Faible écart-type = perceptions alignées, fort écart-type = perceptions divergentes.
- **Carte de chaleur 6 dimensions par 4 profils** : matrice `score moyen par (dimension, role)`. Les dimensions non couvertes par le questionnaire invité raccourci (Données, Infrastructure, Gouvernance) sont remplies depuis le score solo du commanditaire et marquées comme telles, pour garder une grille 6x4 lisible sans induire en erreur. Rendu graphique : palette claire du thème actuel (`ChartTheme::light_paper()`), intensité par dégradé de bordeaux. Voir "Génération du rapport étendu" et T-02-14.
- **Top 3 zones de friction** : les 3 dimensions où l'écart `score moyen profil Decideur` moins `score moyen profils terrain (manager + operationnel)` est le plus élevé en valeur absolue. C'est la transposition multi-répondant du "gap perception" solo de `SCORING.md` (ligne 67), appliquée entre profils plutôt qu'entre déclaratif et signaux externes. Référence : Sopra Steria 2025, gap dirigeants vs managers de 21 points (cité dans `SCORING.md` et `RESEARCH_BASE.md`).
- **Warning sample size faible** : si le nombre total de répondants est inférieur ou égal à 3, ou si un profil n'a aucun répondant, le rapport affiche un avertissement explicite que l'écart-type est peu robuste statistiquement (mitigation du risque qualité de la spec). Constante documentée `MIN_ROBUST_SAMPLE: usize = 4`.

```rust
pub struct ConsensusReport {
    pub by_dimension: Vec<DimensionConsensus>,   // moyenne + ecart-type
    pub heatmap: Heatmap6x4,                      // score moyen par (dimension, role)
    pub top_frictions: [Friction; 3],            // 3 plus grands ecarts COMEX vs terrain
    pub respondent_count: usize,
    pub low_sample_warning: bool,                // respondent_count <= 3
}

pub struct DimensionConsensus {
    pub dimension: Dimension,
    pub mean: f32,
    pub std_dev: f32,        // ecart-type entre repondants
}
```

Toutes ces fonctions sont pures (entrée : `&[ExtendedResponse]`, sortie : `ConsensusReport`), donc testables sans DB.

### Génération du rapport étendu : extension du pipeline PDF spec 03

Le rapport étendu **réutilise** le pipeline Typst actuel (`report::pdf`, le `TypstWorld`, le `theme.typ`, les `components`, les polices embarquées, le payload `data.json`). On ne duplique pas le moteur ni le design system.

Point d'attention important : depuis la baseline de ce plan, le rapport solo a beaucoup évolué (specs 06, 08, 09, 10). Le thème n'est plus l'ancien "luxe sombre et or" : il est passé au thème **"Editorial ivoire et bordeaux"** (spec 08). Les jetons de `theme.typ` sont aujourd'hui : `paper`, `paper-warm`, `paper-pale`, `white`, `bordeaux` (+ `bordeaux-deep`, `bordeaux-light`), `ink`, `ink-soft`, `muted`, `muted-light`, `hairline`, `night`, `night-soft`. Le drapeau `light-mode = true` pose une base claire. Les polices sont Instrument Serif (titres serif) et DM Sans (corps). Le helper de filet d'accent s'appelle `rule-accent` (ex `rule-gold`). Il n'y a plus de gold/blue/yellow. Le rapport étendu **hérite de cet état actuel**, pas de l'ancien.

- Nouvelle struct `ExtendedReportData` qui embarque le `ReportData` solo existant (le rapport étendu reprend la structure du solo, AC #8) plus un bloc `consensus: ConsensusReport`, `verbatims: Vec<Verbatim>`, et un plan d'action ajusté qui priorise les dimensions de friction. Le `ReportData` actuel expose déjà des champs racine `company` (`CompanyProfile`, spec 10) et `data_sources` (provenance, spec 06), en plus de `meta`/`summary`/`score`/`dimensions`/`use_case`/`action_plan`/`methodology`. L'audit étendu **conserve** ces champs : il étend le rapport solo, il ne le remplace pas. La couverture `cover.typ` (bloc nuit + logo + champs entreprise enrichis) et la section provenance `data_provenance.typ` restent présentes dans le rapport étendu.
- Nouveaux templates Typst inclus dans le document principal, après les sections solo et avant la méthodologie : `consensus.typ`, `heatmap.typ`, `friction.typ`, `verbatims.typ`. Le template principal `report.typ` reçoit un drapeau `data.extended` qui, s'il est présent, déclenche le rendu des sections additionnelles. Ces nouvelles sections **utilisent exclusivement les jetons du thème actuel** (`bordeaux`, `ink`, `ink-soft`, `paper`, `paper-warm`, `muted`, `hairline`, etc.) et les helpers existants (`section-title`, `subsection-title`, `caption-text`, `pill`, `rule-accent`). Aucune couleur en dur, aucun gold/blue/yellow, pas de retour au fond encre par défaut.
- Ordre des sections et pagination : les sections étendues s'insèrent dans la séquence existante (cover, sections solo, ..., `data_provenance`, methodology) sans la casser. La méthodologie et la provenance restent en fin de document. Le critère de non régression est que la pagination du rapport solo n'est pas dégradée par l'insertion.
- La heatmap 6x4 est générée en SVG par `plotters` (déjà présent) via `report::extended_charts::heatmap_svg`, puis embarquée comme image, exactement comme le radar et les barres. Elle suit la palette claire actuelle de `charts.rs` : fond papier `#F4EEE4`, libellés en encre `#1E1815`, `FONT_FAMILY = "DM Sans"`, en cohérence avec `ChartTheme::light_paper()`. L'intensité des écarts est rendue par un **dégradé de bordeaux** (du bordeaux clair `#D89AA6` ou d'un papier pâle pour les écarts faibles, vers le bordeaux profond `#4E1722` pour les écarts forts), sur l'accent signature `#7A2436`. Pas de gold/blue, pas de couleur en dur hors de la palette du design system. Voir T-02-14 et la sous-section de coordination ci-dessous.
- Les libellés des sections additionnelles passent par le `Catalog` i18n (sections `[extended]` dans `fr.toml` et `en.toml`), pour respecter le bilingue FR/EN sans mélange (invariant de la spec 03).
- Le rendu reste en `spawn_blocking` (compilation Typst CPU-bound), appelé par le scheduler, pas par un handler HTTP. Pas de contrainte de latence interactive ici.

### Coordination avec l'état actuel du rapport (specs 06, 08, 09, 10)

Depuis la baseline de ce plan, le rapport solo a évolué. Le rapport étendu doit s'y aligner. Dépendances à respecter :

| Spec | Évolution du rapport solo | Conséquence pour l'audit étendu |
|---|---|---|
| 08 | Thème "Editorial ivoire et bordeaux", jetons `paper`/`bordeaux`/`ink`/`muted`/`hairline`/`night`, polices Instrument Serif + DM Sans, helper `rule-accent`. Plus de gold/blue/yellow. `light-mode = true`. | Les sections étendues (`consensus.typ`, `heatmap.typ`, `friction.typ`, `verbatims.typ`) réutilisent `theme.typ` et ses helpers, jetons actuels uniquement. Aucun retour à l'ancien thème sombre/or. |
| 08 | `charts.rs` : `ChartTheme::light_paper()` est le thème par défaut (fond papier, accent bordeaux, axes hairline, libellés encre, `FONT_FAMILY = "DM Sans"`). `dark()` conservé mais inactif. | La heatmap 6x4 suit `light_paper()` : fond papier, dégradé de bordeaux pour l'intensité, libellés encre, DM Sans. |
| 10 | `ReportData` expose un champ racine `company` (`CompanyProfile`) et une couverture `cover.typ`. | `ExtendedReportData` conserve `company` et la couverture. L'entête entreprise enrichie est commune solo et étendu. |
| 06 | `ReportData` expose `data_sources` (provenance) et une section `data_provenance.typ`. | L'audit étendu conserve la provenance. Elle reste en fin de document, avant ou avec la méthodologie. |
| 09 | Polices embarquées : 5 faces (Instrument Serif + DM Sans), plus Inter/Playfair conservées dans `fonts.rs`. | Les SVG et les libellés Typst des sections étendues ciblent DM Sans (face réellement embarquée et famille de corps). Pas d'Inter ni de Playfair dans les nouvelles sections. |

Toute mention résiduelle d'Inter, Playfair, gold, du fond encre par défaut ou de `ChartTheme::dark` pour le rapport étendu est caduque : la cible est le thème ivoire/bordeaux et `ChartTheme::light_paper()`.

### Purge RGPD : implémentation

Conforme aux AC #5, #9 et au risque RGPD de la spec.

- **Dès la soumission** : `extended_response` est anonyme par construction (rattachée au rôle, jamais à un token ou un email). L'anonymisation à l'agrégation est donc structurelle, pas un traitement a posteriori (AC #5).
- **À J+30 après envoi du rapport** : `purge::purge_due` exécute, pour toute campagne `state='report_sent'` dont `report_sent_at < now - 30 jours` :

```sql
UPDATE invitation SET token = NULL, invitee_email = NULL
    WHERE campaign_id IN (campagnes dues);
UPDATE campaign SET commissioner_email = NULL, state = 'purged', purged_at = ?
    WHERE id IN (campagnes dues);
```

Les `extended_response` et les scores de consensus sont **conservés** (donnée anonyme, utile pour le benchmark V3). Après purge, plus aucun lien token vers une réponse n'existe, donc aucune réponse ne peut être retracée vers une personne (AC #9). La purge est idempotente (filtre sur `state='report_sent'`, une campagne purgée passe à `purged` et n'est plus reprise).

La purge est invoquée à chaque tick du scheduler, juste après la clôture/envoi. Pas de tâche séparée : un seul thread de fond, un seul point d'orchestration.

### Anti-abus : 1 audit étendu gratuit par SIREN / 6 mois

Recommandation de la spec, retenue. À la création d'une campagne (`POST /audit/:id/extend`), `antiabuse::can_create_extended(db, siren, now)` vérifie qu'aucune campagne pour ce SIREN n'a `opened_at` dans les 6 derniers mois. Si une existe, on renvoie 409 avec un message clair en FR/EN invitant à contacter Lunatech pour une offre commerciale. Le SIREN est dénormalisé sur `campaign` pour que cette vérification survive à la purge des emails (le SIREN n'est pas une donnée nominative de personne physique, il identifie l'entreprise).

## Points d'intégration

### Avec l'audit solo

- La campagne se rattache à `assessment.id` via `campaign.assessment_id`. Aucune modification de la table `assessment` ni de `Assessment` n'est requise.
- La page de proposition `/audit/:id/extend` est atteinte depuis la page de résultats solo (un bouton ou lien ajouté dans `templates/results.html`), après le téléchargement du PDF solo (AC #1).
- Le scoring invité réutilise `scoring::dimensions` pour rester sur la même échelle que le solo, condition d'une heatmap cohérente.
- Le SIREN et le score solo du commanditaire sont lus depuis `assessment` pour compléter les dimensions non couvertes par le questionnaire invité dans la heatmap.

### Avec le rapport PDF (spec 03)

- Réutilise `report::token` (génération token, expiry 30 jours, base64url), `report::reference` (numéro `LUNA-...`), le `TypstWorld`, le `theme.typ` actuel (Editorial ivoire/bordeaux, jetons et helper `rule-accent`), les `components`, les polices embarquées (Instrument Serif + DM Sans) et le logo. Le rapport étendu hérite aussi de la couverture `cover.typ` (spec 10) et de la section provenance `data_provenance.typ` (spec 06).
- Réutilise la route `GET /rapport/:token` pour servir le rapport étendu envoyé par email.
- Réutilise le module `email/` et son trait `EmailProvider`, en y substituant `SmtpProvider` (lettre) à `ResendProvider`. Cette substitution profite aussi à l'envoi du rapport solo de la spec 03 : les deux features convergent sur SMTP.
- Réutilise le module `i18n/` et le `Catalog`, en ajoutant une section `[extended]` aux deux fichiers `locales/*.toml`.

## Erreurs

Nouvelles variantes ajoutées à `AppError` (en plus de celles de la spec 03 : `EmailSend`, `ReportTokenInvalid`, `ReportTokenExpired`, etc.) :

```rust
#[error("campagne d'audit etendu introuvable")]
CampaignNotFound,

#[error("lien d'invitation invalide")]
InvitationInvalid,

#[error("cette campagne est close, les reponses ne sont plus acceptees")]
CampaignClosed,

#[error("vous avez deja repondu a cette invitation")]
AlreadyResponded,

#[error("nombre d'invites invalide : attendu 3 a 8, recu {0}")]
InviteCountInvalid(usize),

#[error("un audit etendu a deja ete lance pour ce SIREN dans les 6 derniers mois")]
ExtendedAuditQuotaReached,

#[error("erreur d'envoi SMTP : {0}")]
SmtpSend(String),
```

Mapping HTTP :

- `CampaignNotFound`, `InvitationInvalid` => `404 Not Found` + page sobre localisée, sans leak.
- `CampaignClosed` => `410 Gone` + page invitant à contacter le commanditaire.
- `AlreadyResponded` => `409 Conflict` + page de remerciement (l'invité a déjà contribué).
- `InviteCountInvalid` => `400 Bad Request` + message FR/EN sur le formulaire de composition.
- `ExtendedAuditQuotaReached` => `409 Conflict` + message d'orientation commerciale.
- `SmtpSend(_)` => **jamais converti en réponse HTTP**. Tracé en `error!` depuis le `tokio::spawn` ou le scheduler. Graceful degradation : l'échec d'envoi d'une invitation ou du rapport ne bloque pas la campagne. Les invitations non envoyées sont retentées au prochain tick (on ne marque `responded_at` que sur soumission réelle, et on peut reconstruire l'envoi depuis l'état campagne). Pour le rapport, si l'envoi échoue, la campagne reste en `closed` et le scheduler retentera au tick suivant (pas de `report_sent_at` posé tant que l'envoi n'a pas réussi).

`SmtpSend` est la variante SMTP demandée. Elle complète (et peut fusionner avec) la variante `EmailSend` de la spec 03 : on conserve `EmailSend` comme variante générique et `SmtpSend` n'est qu'une précision de message, à arbitrer en implémentation pour ne pas dupliquer.

## Stratégie de vérification observable

- **Unit `extended::trigger::should_close`** : table de cas. 2 réponses à J+1 => false. 3 réponses à J+1 => true. 0 réponse à J+6 => false. 0 réponse à J+7 => true. Bornes exactes du seuil 7 jours et du seuil 3 réponses. Couvre AC #7.
- **Unit `extended::consensus`** : écart-type connu sur un jeu de réponses fabriqué (par exemple trois 80 => std_dev 0 ; 60/80/100 => std_dev attendu calculé à la main). Top frictions : jeu où Decideur note 90 et terrain note 50 sur une dimension => cette dimension en tête. `low_sample_warning` true pour n<=3. Couvre AC #8 et le risque qualité.
- **Unit `extended::questionnaire`** : la constante contient exactement 6 questions, mappées à Stratégie/Talent/Culture, dont une question libre. Couvre AC #4.
- **Unit `extended::verbatim`** : extraction de 3 à 6 citations depuis un jeu de champs libres, association au rôle, absence de fuite d'email dans les verbatims. Property-test : un email injecté dans un champ libre n'apparaît pas dans le verbatim publié.
- **Unit `extended::antiabuse`** : une campagne ouverte il y a 5 mois pour un SIREN => `can_create_extended` false. 7 mois => true. Couvre l'anti-abus.
- **Unit purge (logique)** : sur DB de test, une campagne `report_sent` à J+31 voit `invitee_email`, `token`, `commissioner_email` passés à NULL et `state='purged'`, tandis que les `extended_response` restent intactes. Une campagne à J+29 n'est pas touchée. Idempotence vérifiée (deux passes). Couvre AC #5, #9.
- **Integration création campagne** : `POST /audit/:id/extend` avec 4 invités => crée 1 campagne + 4 invitations, état `open`, et 4 messages reçus par le `StubProvider`. Avec 2 invités => 400. Avec un SIREN déjà utilisé < 6 mois => 409. Couvre AC #2, #3.
- **Integration questionnaire invité** : `GET /invite/:token-valide` => 200 + formulaire une page. `POST` => enregistre une `extended_response` par rôle. Deuxième `POST` même token => 409 `AlreadyResponded`. `GET /invite/:token-inconnu` => 404. Token d'une campagne close => 410. Couvre AC #3, #4.
- **Integration suivi** : `GET /campaign/:id/tracking` => compteur par rôle, et le corps ne contient aucune réponse individuelle (assertion d'absence des valeurs de réponse). Couvre AC #6.
- **Integration clôture par volume** : 3 réponses soumises => transition opportuniste `open -> closed` détectée par le scheduler de test (tick forcé), rapport généré, `StubProvider` reçoit 1 email commanditaire, `state='report_sent'`. Couvre AC #7, #8.
- **Integration clôture par délai** : campagne ouverte avec `opened_at` reculé à J-8, 0 réponse, tick scheduler => `closed` puis `report_sent`. Couvre AC #7.
- **Integration SMTP graceful degradation** : `FailingProvider` qui renvoie toujours `SmtpSend`. La création de campagne renvoie 200 (parcours OK), un `error!` est émis (capture `tracing-test`), et la campagne reste exploitable. Au scan, l'envoi du rapport échoue => `report_sent_at` reste NULL, retenté au tick suivant.
- **Integration rendu PDF étendu** : génère un `ExtendedReportData` fixture, `render_extended_pdf`, vérifie via `lopdf` la présence des sections additionnelles (`consensus`, libellés heatmap, `friction`, au moins un verbatim) en plus des sections solo. Vérifie l'absence d'em dash et d'emoji. Vérifie qu'aucune chaîne email canary n'apparaît dans le PDF. Couvre AC #8.
- **Test SQL migration** : la migration tourne sur DB neuve et sur DB peuplée d'audits solo existants. Les FK vers `assessment` sont valides.
- **Manuel** : `cargo run` avec `EMAIL_PROVIDER=stub`, parcours complet solo puis extension, vérification des logs d'envoi simulé et ouverture du PDF étendu dans Aperçu.

Aucun test n'envoie d'email réel. `EMAIL_PROVIDER=stub` par défaut en CI, le transport `lettre` n'est instancié qu'avec `EMAIL_PROVIDER=smtp`.

## Risques et arbitrages

- **Robustesse statistique à n=3** : assumée et mitigée par le `low_sample_warning` affiché dans le rapport. L'écart-type sur 3 points est indicatif, pas inférentiel. Documenté dans le PDF, conforme à la spec.
- **Mono-instance pour le scheduler** : le scan périodique suppose un seul binaire. Acceptable en V1 (outil free tier, faible volume). La V2 multi-instance nécessitera un verrou (UPDATE atomique RETURNING ou advisory lock applicatif). Documenté, non bloquant.
- **Délivrabilité email** : entièrement dépendante du relais SMTP et de la config DNS (SPF/DKIM/DMARC) du domaine expéditeur. Hors code, ticket ops à porter avant prod. Le code n'a aucun moyen de garantir la délivrabilité, seulement de tracer l'échec d'envoi.
- **Renversement de la décision provider de la spec 03** : on substitue SMTP/lettre à Resend. Impact : le rapport solo (spec 03) passe aussi par SMTP. Bénéfice : un seul mécanisme d'envoi, cohérent, sans lock-in. Coût : perte du dashboard de bounces Resend, compensé par les logs `tracing` et la responsabilité de monitoring déléguée au relais.
- **Verbatims et fuite de PII** : un invité pourrait taper un nom dans le champ libre. Mitigation V2 : sélection simple plus filtrage basique des marqueurs nominatifs évidents. NLP avancé reporté V3 (hors scope spec). Le champ libre est borné à 160 caractères pour limiter le risque.
- **Latence de clôture par délai** : bornée par l'intervalle de scan (15 min), négligeable face au SLA de 7 jours.

## Estimation

- Taille : environ 1100 à 1400 lignes de Rust (extended ~600, scheduler ~120, consensus ~200, report étendu ~250, email SMTP ~120, routes ~250) + environ 350 lignes de templates HTML (FR + EN) + environ 200 lignes de templates Typst + migration SQL ~60 lignes + sections locales TOML ~80 lignes.
- Effort : environ 22 à 30 heures cumulées. Détail : 4 h modèle de données et migration, 3 h module campagne/invitation/réponse, 3 h consensus + heatmap, 3 h scheduler + trigger + purge, 3 h SMTP/lettre + bascule du provider, 3 h templates HTML bilingues + routes, 3 h sections Typst étendues, 4 h tests (unit + integration + graceful degradation).
- Nombre de tâches estimées : environ 14 à 18 tâches atomiques.

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
