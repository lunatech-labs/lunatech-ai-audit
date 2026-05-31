# Tasks : Rapport PDF client marqué Lunatech

**Spec** : `spec.md`
**Plan** : `plan.md`
**Total** : 27 tâches, estimées ~16 à 20 heures.

## Légende

- [ ] tâche à faire
- [x] tâche complétée

## État du code au moment de la décomposition

Le plan a été rédigé le 2026-05-30, avant l'implémentation des specs 04 à 11. Une grande partie du pipeline PDF existe déjà et **ne doit pas être réécrite** :

- `src/report/` contient déjà `charts.rs` (radar + barres benchmark), `data.rs` (`ReportData`), `pdf.rs` (`build` synchrone), `fonts.rs` (polices embarquées), `typst_env.rs` (impl `World`).
- Les templates Typst existent : `cover.typ`, `score.typ`, `dimensions.typ`, `action_plan.typ`, `methodology.typ`, `summary.typ`, `usecase.typ`, `data_provenance.typ`.
- La route `GET /audit/:id/report.pdf` (`routes/report.rs::download_pdf`) fonctionne, avec `pdf_filename` déjà en place.
- `CLAUDE.md` acte déjà la convention bilingue FR + EN.

**Acceptance criteria déjà couverts par le code existant** : 1, 2 (nom de fichier à localiser, voir T-03-14), 3, 4, 5, 6, 7, 8, 9, 10, 11, 12 (à étendre EN), 14, 15, 16.

**Acceptance criteria restant à couvrir** (objet de ces tâches) : 13, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33.

Chaque tâche cible donc un delta réel et observable. Les tâches qui touchent le rendu Typst doivent préserver le rendu actuel des sections déjà en place.

---

## Fondations

### T-03-01 Déclarer les nouvelles dépendances Cargo

**Description** : Ajouter à `Cargo.toml` les crates requises par la suite : `blake3` 1.5, `rand` 0.8, `base64` 0.22, `toml` 0.8, `accept-language` 3, `tower-sessions` 0.12. Vérifier d'abord si certaines sont déjà présentes transitivement et ne déclarer que les manquantes. Ajouter `lopdf`, `insta` et `tracing-test` en `dev-dependencies` pour les tests à venir.
**Fichiers** : `Cargo.toml`
**Dépend de** : aucune
**Critère d'acceptation** : `cargo build` réussit, `cargo tree` liste les six crates runtime, aucune autre dépendance lourde ajoutée (pas de `lettre`, `fluent-rs`, `rust-i18n`).
**Effort estimé** : ~20 min

- [x] Réalisée

---

### T-03-02 Étendre `AppError` avec les variantes du rapport

**Description** : Ajouter à `AppError` les variantes `AuditIncomplete`, `PdfRender(String)`, `PdfTimeout`, `EmailSend(String)`, `ReportTokenInvalid`, `ReportTokenExpired`, `LocaleInvalid(String)`, avec leurs messages `thiserror` (cf. plan section Erreurs). Définir le mapping HTTP dans l'`IntoResponse` existant : `AuditIncomplete` -> 409, `PdfRender` -> 500, `PdfTimeout` -> 504, `ReportTokenInvalid` -> 404, `ReportTokenExpired` -> 410, `LocaleInvalid` -> 400. `EmailSend` n'est jamais converti en réponse HTTP (tracé seulement).
**Fichiers** : `src/error.rs`
**Dépend de** : aucune
**Critère d'acceptation** : `cargo build` réussit, un test unitaire vérifie le code HTTP retourné par chaque variante.
**Effort estimé** : ~30 min

- [x] Réalisée

---

### T-03-03 Ajouter les clés de configuration email et contact

**Description** : Étendre `AppConfig` (`src/config.rs`) avec `base_url` (requis), `email_provider` (défaut `stub`), `email_provider_api_key` (requis si `resend`), `email_from` (requis), `email_reply_to` (fallback `email_from`), `lunatech_contact_email` (défaut `ai-audit@lunatech.com`, validé par regex simple, warn + fallback si invalide). Échec démarrage avec message clair si `base_url` ou `email_from` absents, ou si provider `resend` sans clé.
**Fichiers** : `src/config.rs`
**Dépend de** : aucune
**Critère d'acceptation** : test unitaire `AppConfig::from_env` couvrant : absence de `LUNATECH_CONTACT_EMAIL` -> défaut, valeur valide acceptée, valeur invalide -> fallback, `resend` sans clé -> erreur de démarrage.
**Effort estimé** : ~40 min

- [x] Réalisée

---

## Internationalisation FR + EN (AC 13, 29, 30, 31, 32)

> **Historique des décisions (portée EN).** Le rapport contenait une prose analytique
> générée en Rust en français (plan 30-60-90 dans `scoring/recommendations.rs`,
> paragraphes de dimensions et résumé dans `report/data.rs`, provenance, libellés
> NAF/tranche/dates), pas uniquement des libellés de templates.
> 1. Première passe : livraison FR seul, charpente EN prête (rendu épinglé FR).
> 2. Seconde passe : activation EN. Toute la prose a été déplacée dans le catalogue i18n
>    et traduite (brouillon EN), `render_locale` débridé, sélecteur de langue exposé,
>    page de résultats localisée. Un canary de parité FR/EN (`report::canary`) garantit
>    l'absence de mélange.
> 3. **Décision PO actée 2026-05-31 : EN désactivé pour l'affichage, pour le moment.**
>    Le rendu est de nouveau épinglé FR (`render_locale` renvoie `Locale::Fr`), le sélecteur
>    de langue est retiré de la page de résultats, le PDF et l'email sortent en FR. **Tout
>    le mécanisme EN et les traductions restent en place** (catalogue, `LocaleExt`, route
>    `POST /preferences/locale`, module email EN, tests canary de parité qui restent verts
>    car ils rendent via `ReportData::build(.., En)` en direct). **Réactivation = faire
>    renvoyer `requested` par `render_locale` + réafficher le sélecteur.** Motif : la copie
>    EN (brouillon agent) doit d'abord être relue par le marketing.
> Conséquence sur les AC : #13 et #31 sont satisfaits **au niveau du code** (traductions
> complètes, parité testée) mais l'exposition EN est **différée** ; #29/#32/#33 (sélecteur,
> nom de fichier EN, locale tokenisée EN) sont implémentés mais non exposés tant que
> l'épinglage FR est en place.

### T-03-04 Définir l'enum `Locale`

**Description** : Créer `src/i18n/mod.rs` avec l'enum `Locale { Fr, En }`, ses impls `as_str`, `default`, `Display`, `FromStr` (acceptant `fr`, `fr-FR`, `en`, `en-US`, etc., rejetant le reste via `AppError::LocaleInvalid`), `serde::Serialize`/`Deserialize` en lowercase. Re-exporter depuis `lib`/`main`.
**Fichiers** : `src/i18n/mod.rs`, `src/main.rs` (déclaration module)
**Dépend de** : T-03-02
**Critère d'acceptation** : table de cas `from_str` (`fr`, `FR`, `fr-FR`, `en-US`, `de`, vide) passe, le rejet renvoie `LocaleInvalid`.
**Effort estimé** : ~30 min

- [x] Réalisée

---

### T-03-05 Catalogue de chaînes `locales/fr.toml` + `locales/en.toml`

**Description** : Créer `locales/fr.toml` et `locales/en.toml` (sections `report`, `report.dimensions`, `report.aicam`, `report.effort`, `report.perception`, `email`, `results_page`, `cta`, `errors`) selon le plan. Créer `src/i18n/catalog.rs` avec la struct typée `Strings` (`#[serde(deny_unknown_fields)]`), la struct `Catalog`, chargement via `include_str!` + `toml::from_str` dans un `OnceLock`, accès `Catalog::global()` et `Catalog::get(locale)`. Copie EN rédigée par l'agent (relecture marketing après merge).
**Fichiers** : `locales/fr.toml`, `locales/en.toml`, `src/i18n/catalog.rs`, `src/i18n/mod.rs`
**Dépend de** : T-03-01, T-03-04
**Critère d'acceptation** : test unitaire de parité qui charge les deux TOML et échoue si l'ensemble des clés diffère ; `Catalog::global()` charge sans panic au démarrage.
**Effort estimé** : ~50 min

- [x] Réalisée

---

### T-03-06 Extracteur Axum `LocaleExt` + résolution `Accept-Language`

**Description** : Créer `src/i18n/extractor.rs` avec `resolve_from_accept_language(header) -> Locale` (via crate `accept-language`, tri par qualité, fallback FR) et l'extracteur `LocaleExt(pub Locale)` impl `FromRequestParts` (`Rejection = Infallible`). Ordre de résolution : session (`tower-sessions`) > `Accept-Language` > `Locale::Fr`. Brancher le `SessionManagerLayer` (cookie signé) dans la construction du `Router`.
**Fichiers** : `src/i18n/extractor.rs`, `src/i18n/mod.rs`, `src/routes/mod.rs`, `src/main.rs`
**Dépend de** : T-03-01, T-03-04, T-03-05
**Critère d'acceptation** : tests sur `resolve_from_accept_language` (table de cas avec `q=`) ; test d'intégration de l'extracteur : session `en` -> En, header `en` sans session -> En, rien -> Fr, session `fr` + header `en` -> Fr (la session prime).
**Effort estimé** : ~50 min

- [x] Réalisée

---

## Numéro de référence LUNA (AC 25, 26, 27)

### T-03-07 Module `report::reference` (BLAKE3 + base32 Crockford)

**Description** : Créer `src/report/reference.rs` avec le newtype `AuditReference(String)` (`as_str`, `Display`) et la fonction pure `audit_reference(audit_id, finished_at: OffsetDateTime) -> AuditReference` produisant `LUNA-YYYYMMDD-XXXXXX` : portion date en UTC, `XXXXXX` dérivé de `audit_id` via `blake3::hash` puis base32 Crockford (alphabet `0123456789ABCDEFGHJKMNPQRSTVWXYZ`, sans I, L, O, U). Aucun I/O, aucun `unwrap`.
**Fichiers** : `src/report/reference.rs`, `src/report/mod.rs`
**Dépend de** : T-03-01
**Critère d'acceptation** : tests : déterminisme (100 appels identiques), format regex `^LUNA-\d{8}-[A-Z0-9]{6}$` sur 1000 tirages, absence de `I L O U` sur 10000 tirages, portion date UTC correcte sur cas limite de fuseau (23:30 Europe/Paris -> jour UTC précédent).
**Effort estimé** : ~50 min

- [x] Réalisée

---

### T-03-08 Injecter et rendre le numéro de référence

**Description** : Ajouter le champ `reference: AuditReference` à `ReportData`, calculé dans le constructeur à partir de `audit_id` et `completed_at`. Le transporter dans le payload `data.json` du `World` Typst sous la clé `reference`. Rendre la référence en couverture (`cover.typ`, sous la raison sociale) et dans le pied de page de `report.typ` (zone gauche, sans collision avec la pagination existante). Vérifier l'invariant AC 27 : `ReportData` ne porte aucun champ email, et les métadonnées Typst (`title`, `author`, `keywords`) n'exposent pas la raison sociale ni d'email.
**Fichiers** : `src/report/data.rs`, `src/report/typst_env.rs`, `templates/report/sections/cover.typ`, `templates/report/report.typ`
**Dépend de** : T-03-07
**Critère d'acceptation** : test d'intégration : extraction texte `lopdf` du PDF rendu contient `LUNA-YYYYMMDD-XXXXXX` au moins deux fois ; test property-based : 50 emails fictifs n'apparaissent jamais dans la sérialisation JSON de `ReportData` ni dans les métadonnées du PDF (canary `unique-canary-xyz@example.test`).
**Effort estimé** : ~50 min

- [x] Réalisée

---

## Section Gap de perception dans le PDF (AC 22, 23, 24)

### T-03-09 Module `report::perception`

**Description** : Créer `src/report/perception.rs` avec l'enum `PerceptionZone { Surevaluation, Coherence, Sousevaluation }`, la constante documentée `PERCEPTION_THRESHOLD: i16 = 15` (doc-comment citant `SCORING.md` lignes 70 à 72), la fonction pure `zone_from_gap(gap: i16) -> PerceptionZone`, les libellés pédagogiques bilingues (intro, méthode de calcul, interprétation par zone, ton neutre et non culpabilisant) via le `Catalog`, et la liste des sources citées (au moins deux parmi Sopra Steria 2025, METR RCT 2025, arXiv 2502.15870). Ajouter `PerceptionSummary` à `ReportData`.
**Fichiers** : `src/report/perception.rs`, `src/report/mod.rs`, `src/report/data.rs`
**Dépend de** : T-03-05
**Critère d'acceptation** : table de cas `zone_from_gap` (+16 -> Surevaluation, +15 -> Coherence, 0 -> Coherence, -15 -> Coherence, -16 -> Sousevaluation, +/-100) ; test libellés : non vides, sans em dash ni emoji, contiennent `calcul`, `+15`, `-15`, formulation neutre (absence de `erreur`, `faux`, `biais`), au moins deux sources listées.
**Effort estimé** : ~50 min

- [x] Réalisée

---

### T-03-10 Template `perception.typ` et insertion dans le rapport

**Description** : Créer `templates/report/sections/perception.typ` affichant le `gap_perception` avec son signe, le libellé de la zone, le paragraphe pédagogique et les sources, en lisant `data.perception` et `data.strings.report.perception`. Insérer la section dans `report.typ` juste après la comparaison sectorielle et avant les forces et écarts.
**Fichiers** : `templates/report/sections/perception.typ`, `templates/report/report.typ`, `src/report/typst_env.rs`
**Dépend de** : T-03-09
**Critère d'acceptation** : trois fixtures (une par zone) rendues ; extraction texte `lopdf` contient le titre de section, la valeur numérique du gap, le libellé de zone attendu et la mention d'au moins deux sources.
**Effort estimé** : ~45 min

- [x] Réalisée

---

## Pipeline de rendu localisé

### T-03-11 Paramétrer les libellés des charts par `Locale`

**Description** : Modifier `report::charts` pour que `radar_svg` et `benchmark_bars_svg` reçoivent leurs libellés (6 axes du radar, légendes benchmark) en paramètre via des structs `&'static str` construites depuis `Catalog::get(locale)`. Aucun lookup runtime dans la boucle de dessin.
**Fichiers** : `src/report/charts.rs`
**Dépend de** : T-03-05
**Critère d'acceptation** : test unitaire `radar_svg` en FR contient `Stratégie`, `Données`, etc. ; en EN contient `Strategy`, `Data`, etc. ; SVG parseable par `usvg`.
**Effort estimé** : ~45 min

- [x] Réalisée

---

### T-03-12 Transporter `Locale` jusqu'à Typst via `data.strings`

**Description** : Ajouter le champ `locale: Locale` à `ReportData`. Dans la construction du payload `data.json`, ajouter les nœuds `strings` (= `Catalog::get(locale)`) et `locale`. Remplacer les chaînes en dur des templates Typst existants (`cover`, `score`, `dimensions`, `action_plan`, `methodology`, `summary`, footer de `report.typ`) par des références `data.strings.*`. Conserver le rendu visuel actuel.
**Fichiers** : `src/report/data.rs`, `src/report/typst_env.rs`, `templates/report/report.typ`, `templates/report/sections/*.typ`
**Dépend de** : T-03-05, T-03-11
**Critère d'acceptation** : le PDF rendu en FR est inchangé visuellement (snapshot `insta` du `.typ` généré relu en review) ; le PDF rendu en EN ne contient aucun mot de la liste canary FR.
**Effort estimé** : ~55 min

- [x] Réalisée

---

### T-03-13 Rendre la génération PDF asynchrone

**Description** : Exposer `report::render_pdf(data: &ReportData) -> AppResult<Vec<u8>>` en `pub async fn` qui délègue la compilation Typst (CPU-bound) dans `tokio::task::spawn_blocking`, enveloppée dans `tokio::time::timeout(Duration::from_secs(5))` (AC 16 -> `PdfTimeout` si dépassement). Appeler `comemo::evict` après chaque rendu. Conserver `build` synchrone interne ou le remplacer.
**Fichiers** : `src/report/pdf.rs`, `src/report/mod.rs`, `Cargo.toml` (déclarer `comemo`, `time`, `ecow`, `usvg` si manquants)
**Dépend de** : T-03-12
**Critère d'acceptation** : test d'intégration : `render_pdf` retourne un `Vec<u8>` commençant par `%PDF-1.`, taille 10 à 200 Ko ; le timeout déclenche `PdfTimeout`.
**Effort estimé** : ~45 min

- [x] Réalisée

---

### T-03-14 Nom de fichier localisé `report::filename`

**Description** : Créer `report::filename(reference: &AuditReference, locale: Locale) -> String` : `rapport-LUNA-...pdf` en FR, `report-LUNA-...pdf` en EN (préfixe via `Catalog`). Conserver `pdf_filename` existant ou le faire dériver de cette fonction.
**Fichiers** : `src/report/filename.rs`, `src/report/mod.rs`
**Dépend de** : T-03-04, T-03-07
**Critère d'acceptation** : table de cas (`Fr`, `En`) sur une référence fixée, assertions sur les chaînes exactes attendues.
**Effort estimé** : ~25 min

- [x] Réalisée

---

### T-03-15 Brancher `download_pdf` sur la locale et le garde-fou d'état

**Description** : Réécrire `routes::report::download_pdf` en async : prendre `LocaleExt`, charger l'`Assessment`, refuser avec `AuditIncomplete` (409 + message localisé) si `completed_at` est `None` (AC 17), appeler `render_pdf`, poser `Content-Type: application/pdf` et `Content-Disposition: attachment; filename=...` localisé via `report::filename` (AC 2, 32).
**Fichiers** : `src/routes/report.rs`
**Dépend de** : T-03-06, T-03-13, T-03-14
**Critère d'acceptation** : test handler : audit terminé -> 200 + headers attendus ; audit incomplet -> 409 + corps FR ; session FR -> `filename="rapport-LUNA-...pdf"`, session EN -> `filename="report-LUNA-...pdf"`.
**Effort estimé** : ~45 min

- [x] Réalisée

---

### T-03-16 Route `POST /preferences/locale`

**Description** : Créer `src/routes/preferences.rs` avec un handler qui lit `locale=fr|en` et `redirect_to` du formulaire, met à jour la session, renvoie 303 vers `redirect_to` (fallback `/`). `locale` invalide -> 400. Enregistrer la route dans `routes/mod.rs`.
**Fichiers** : `src/routes/preferences.rs`, `src/routes/mod.rs`
**Dépend de** : T-03-06
**Critère d'acceptation** : test d'intégration : `locale=en` + `redirect_to=/audit/abc/result` -> 303 vers la cible + session mise à jour ; `locale=de` -> 400 ; sans `redirect_to` -> 303 vers `/`.
**Effort estimé** : ~40 min

- [x] Réalisée

---

### T-03-17 Sélecteur de langue HTMX sur la page de résultats

**Description** : Ajouter à `templates/results.html` un sélecteur de langue (formulaire `hx-post="/preferences/locale"`, champ caché `redirect_to`, boutons `fr`/`en` avec `aria-pressed` reflétant la locale résolue). Étendre `ResultsTemplate` pour porter la locale courante et les libellés du sélecteur via `Catalog`. Localiser les libellés de la page de résultats.
**Fichiers** : `templates/results.html`, `src/routes/report.rs`
**Dépend de** : T-03-16
**Critère d'acceptation** : la page de résultats affiche les deux boutons ; après POST, la page se recharge dans la nouvelle langue (vérifié manuellement + test snapshot du fragment).
**Effort estimé** : ~40 min

- [x] Réalisée

> **IMPLÉMENTÉ puis RETIRÉ de l'affichage (décision PO 2026-05-31).** Le sélecteur avait
> été exposé et débridait le rendu EN. Il a été **retiré de la page de résultats** et le
> rendu re-épinglé FR, le temps que la copie EN soit relue par le marketing. Le code reste
> en place (`POST /preferences/locale` T-03-16, `LocaleExt` T-03-06) : réafficher le
> formulaire dans `templates/results.html` + débrider `render_locale` suffit à le réactiver.

---

## Page CTA "Prochaines étapes avec Lunatech" (AC 28)

### T-03-18 Template `cta.typ` et sections `[cta]` des catalogues

**Description** : Créer `templates/report/sections/cta.typ` (demi-page) avec accroche, trois modalités (atelier de cadrage offert, prototypage rapide 4 à 6 semaines, accompagnement long), bloc contact lisant `data.contact_email` et `data.reference`, mention "offert et sans engagement". Ajouter les sections `[cta]` dans `fr.toml` et `en.toml`. Injecter `contact_email` (= `cfg.lunatech_contact_email`) dans le payload `data.json`. Insérer la section dans `report.typ` entre le plan 30-60-90 et la méthodologie.
**Fichiers** : `templates/report/sections/cta.typ`, `templates/report/report.typ`, `locales/fr.toml`, `locales/en.toml`, `src/report/typst_env.rs`
**Dépend de** : T-03-03, T-03-12
**Critère d'acceptation** : extraction texte `lopdf` contient le titre, les trois modalités, `4 à 6 semaines`, l'email injecté, `offert et sans engagement` et le numéro de référence ; canary : aucun em dash, emoji, ni superlatif (`exceptionnel`, `incontournable`, `leader`, `révolutionnaire`) dans la page, dans les deux langues.
**Effort estimé** : ~50 min

- [x] Réalisée

---

## Email, token de partage et route publique (AC 18, 19, 20, 21, 33)

### T-03-19 Migration : colonnes de token de partage

**Description** : Créer `migrations/0003_add_report_token_to_assessment.sql` ajoutant `report_token TEXT`, `report_token_expires_at DATETIME`, `report_token_locale TEXT CHECK (... IN ('fr','en'))`, **et `completed_at TEXT`** (date de finalisation de l'audit), plus un index unique sur `report_token`. Colonnes nullables pour les audits historiques. Mettre à jour `Assessment::load` pour aussi sélectionner `created_at` et `completed_at`, et ajouter ces deux champs à la struct `Assessment`. NB : `completed_at` est requis par les AC #17/#19/#25/#26 (le modèle ne le portait pas, le plan le supposait à tort présent).
**Fichiers** : `migrations/0003_add_report_token_to_assessment.sql`, `src/models/assessment.rs`
**Dépend de** : aucune
**Critère d'acceptation** : la migration tourne sur une DB neuve et sur une DB déjà peuplée ; `sqlx` charge un `Assessment` avec ces colonnes à `NULL` sans erreur ; `Assessment` expose `created_at` et `completed_at`.
**Effort estimé** : ~30 min

- [x] Réalisée

---

### T-03-20 Module `report::token`

**Description** : Créer `src/report/token.rs` : `generate() -> String` (32 octets `OsRng` -> base64url sans padding, 43 caractères), `validate(&str) -> bool` (charset et longueur), `report_link_expiry(now) -> DateTime<Utc>` (now + 30 jours).
**Fichiers** : `src/report/token.rs`, `src/report/mod.rs`
**Dépend de** : T-03-01
**Critère d'acceptation** : tests : longueur 43 et charset base64url ; 10000 appels uniques ; `report_link_expiry(now)` exactement `now + 30 jours` ; `validate` rejette longueur et charset hors norme.
**Effort estimé** : ~30 min

- [x] Réalisée

---

### T-03-21 Trait `EmailProvider` + impls Resend et Stub

**Description** : Créer `src/email/mod.rs` et `src/email/provider.rs` : struct `OutgoingEmail`, trait `EmailProvider { async fn send(&self, &OutgoingEmail) -> Result<(), EmailError> }`, `ResendProvider` (POST `https://api.resend.com/emails` via `reqwest`, timeout 3 s), `StubProvider` (mémoire, pour dev et test). Sélection via `AppConfig::email_provider`.
**Fichiers** : `src/email/mod.rs`, `src/email/provider.rs`, `src/main.rs`
**Dépend de** : T-03-01, T-03-03
**Critère d'acceptation** : test : `StubProvider::send` enregistre le message en mémoire ; un `FailingProvider` de test renvoie `EmailError`. Compilation OK, pas de SDK Resend ajouté.
**Effort estimé** : ~45 min

- [x] Réalisée

---

### T-03-22 Templates email Askama FR/EN

**Description** : Créer `templates/email/fr/report_link.{html,txt}.askama` et `templates/email/en/report_link.{html,txt}.askama` (intro, bouton CTA vers le lien tokenisé, ligne `Référence : LUNA-...`, signature Lunatech, mention expiration 30 jours). Créer `src/email/templates.rs` avec les structs de contexte par langue et le rendu. Le sujet est résolu en Rust depuis `Catalog::get(locale).email.subject` avec interpolation de la référence. Sans em dash ni emoji.
**Fichiers** : `templates/email/{fr,en}/report_link.html.askama`, `templates/email/{fr,en}/report_link.txt.askama`, `src/email/templates.rs`
**Dépend de** : T-03-05
**Critère d'acceptation** : test : rendu HTML et texte FR et EN contiennent le lien complet avec token, la référence `LUNA-...`, la mention 30 jours ; sujet FR commence par `Votre rapport`, sujet EN par `Your AI Readiness report` ; aucun em dash ni emoji.
**Effort estimé** : ~50 min

- [x] Réalisée

---

### T-03-23 Orchestration `email::send_report_link`

**Description** : Créer `email::send_report_link(state, audit_id, locale) -> AppResult<()>` : charge l'`Assessment`, génère le token et son expiration s'il n'existe pas, persiste `report_token`, `report_token_expires_at` et `report_token_locale` (locale figée à l'envoi, AC 33), compose le `OutgoingEmail` (sujet + corps via les templates de la locale), appelle le provider. Idempotent : token actif réutilisé sans changer la locale d'origine.
**Fichiers** : `src/email/mod.rs`, `src/models/assessment.rs`
**Dépend de** : T-03-19, T-03-20, T-03-21, T-03-22
**Critère d'acceptation** : test d'intégration avec `StubProvider` : `send_report_link(_, _, En)` -> le stub reçoit 1 message au sujet EN, corps issu de `templates/email/en/`, et `report_token_locale = 'en'` persisté ; test miroir FR.
**Effort estimé** : ~50 min

- [x] Réalisée

---

### T-03-24 Déclencher l'envoi à la fin de l'audit (fire and forget)

**Description** : Dans le handler de fin de parcours (`routes/questionnaire.rs`, dernière étape), **persister `completed_at = Utc::now()`** (une seule fois, à la première finalisation ; ne pas écraser si déjà posé, pour préserver l'idempotence du numéro de référence et de la date d'audit). Puis lancer `tokio::spawn(email::send_report_link(state, audit_id, locale))` avec la locale résolue via `LocaleExt`. Tout échec est tracé en `error!(audit_id, error)` sans interrompre la réponse utilisateur (AC 21). Une fois `completed_at` disponible, basculer `ReportData::build` (et `meta.audit_date`) pour dériver la date de la référence LUNA de `completed_at.or(created_at)` plutôt que de `Utc::now()` (corrige le `now()` interim posé en T-03-08, satisfait AC #25/#26 : référence stable identique entre l'email et un téléchargement ultérieur).
**Fichiers** : `src/routes/questionnaire.rs`
**Dépend de** : T-03-23
**Critère d'acceptation** : test de graceful degradation : avec un `FailingProvider`, la fin d'audit renvoie une réponse OK, le téléchargement direct reste possible, et un log `error!` est émis (capture via `tracing-test`).
**Effort estimé** : ~40 min

- [x] Réalisée

---

### T-03-25 Route publique `GET /rapport/:token`

**Description** : Créer `src/routes/public_report.rs` : valider charset/longueur du token (404 si malformé, sans toucher la DB), `SELECT ... WHERE report_token = ?` (404 + page FR si inconnu), vérifier l'expiration (410 + `expired.html` localisé si dépassé, AC 19), refuser si audit non terminé (409). Lire la locale depuis `report_token_locale` (ignore la session, AC 33), rendre le PDF via `render_pdf`, servir en `Content-Disposition: inline`. Créer les pages `templates/public_report/{fr,en}/{expired,not_found}.html`. Enregistrer la route.
**Fichiers** : `src/routes/public_report.rs`, `src/routes/mod.rs`, `templates/public_report/{fr,en}/expired.html`, `templates/public_report/{fr,en}/not_found.html`
**Dépend de** : T-03-06, T-03-13, T-03-19
**Critère d'acceptation** : tests d'intégration : token valide -> 200 PDF ; token inconnu -> 404 sans leak ; token expiré -> 410 + page FR ; token malformé -> 404 sans requête DB ; token `report_token_locale='en'` -> PDF en libellés EN même avec session FR.
**Effort estimé** : ~55 min

- [x] Réalisée

---

## Garde-fous transverses et documentation

### T-03-26 Tests canary FR/EN, em dash et emoji

**Description** : Ajouter la suite canary transverse : aucun mot de la liste FR (`Stratégie`, `Données`, `Méthodologie`, `Référence`, `Niveau`, `Optimisé`, `Reproductible`, `Défini`, `écart`, `faible`, `moyen`, `élevé`) dans le PDF EN, et inversement pour la liste EN dans le PDF FR (AC 13, 31) ; aucun codepoint U+2014, U+2013 ni emoji dans les deux rendus PDF, dans les emails et dans les fichiers `locales/*.toml`.
**Fichiers** : `tests/canary_i18n.rs` (ou module de tests dédié)
**Dépend de** : T-03-12, T-03-18, T-03-22
**Critère d'acceptation** : la suite canary passe ; l'ajout volontaire d'un mot de l'autre langue ou d'un em dash dans un TOML fait échouer un test.
**Effort estimé** : ~40 min

- [x] Réalisée

---

### T-03-27 Mettre à jour `RESEARCH_BASE.md` (URL METR RCT 2025)

**Description** : Ajouter dans `specs/00-foundations/RESEARCH_BASE.md` la référence METR RCT 2025 avec l'URL canonique `https://arxiv.org/abs/2507.09089` (et le billet `https://metr.org/blog/2025-07-10-early-2025-ai-experienced-os-dev-study/`), pour cohérence avec les sources citées dans la section Gap de perception du rapport (AC 24).
**Fichiers** : `specs/00-foundations/RESEARCH_BASE.md`
**Dépend de** : aucune
**Critère d'acceptation** : la référence METR RCT 2025 et son URL arXiv apparaissent dans le fichier, sans em dash.
**Effort estimé** : ~15 min

- [x] Réalisée

---

## Suite

Pour démarrer l'implémentation, lancer `/implement T-03-01` dans Claude Code.
