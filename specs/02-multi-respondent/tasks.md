# Tasks : Audit étendu multi-répondants

**Spec** : `specs/02-multi-respondent/spec.md`
**Plan** : `specs/02-multi-respondent/plan.md`
**Total** : 18 tâches, estimées ~22 à 30 heures.

## Prérequis inter-specs

Cette feature réutilise des briques posées par la **spec 03 (rapport PDF client)** : module `email/` et son trait `EmailProvider`, `report::token`, `report::reference`, le `TypstWorld` et les polices, et le module `i18n/` (`Catalog`). La spec 03 doit être implémentée (ou ces modules disponibles) avant les tâches qui en dépendent, signalées ci-dessous par la mention "prérequis spec 03". Les tâches du domaine étendu pur (modèle de données, trigger, consensus, anti-abus) ne dépendent pas de la 03 et peuvent démarrer immédiatement.

## Légende

- [ ] tâche à faire
- [x] tâche complétée

---

### T-02-01 Migration SQL des tables de l'audit étendu

**Description** : Créer la migration `migrations/2026XXXXXX_add_extended_audit.sql` avec les trois tables `campaign`, `invitation`, `extended_response` et leurs index, exactement comme spécifié dans le plan (contraintes CHECK sur `locale`, `state`, `expected_role`, `role` ; FK vers `assessment`). `extended_response` ne référence volontairement ni `invitation` ni token (dissociation RGPD).
**Fichiers** : `migrations/2026XXXXXX_add_extended_audit.sql`
**Dépend de** : aucune
**Critère d'acceptation** : `sqlx migrate run` (ou `cargo test` avec migrations) passe sur une base neuve et sur une base peuplée d'audits solo. Les FK vers `assessment` sont valides. Vérifiable : insertion d'une `extended_response` sans colonne token possible.
**Effort estimé** : ~45 min

- [ ] Réalisée

---

### T-02-02 Configuration SMTP dans AppConfig

**Description** : Ajouter à `AppConfig` les clés `EMAIL_PROVIDER` (`smtp`|`stub`, défaut `stub`), `SMTP_HOST`, `SMTP_PORT` (défaut 587), `SMTP_LOGIN`, `SMTP_PASSWORD`, `EMAIL_FROM`, `EMAIL_REPLY_TO`, plus `SCHEDULER_INTERVAL_SECS` (défaut 900). Validation au démarrage : si `EMAIL_PROVIDER=smtp`, alors host/login/password/from requis, échec rapide avec message clair sinon. Le mot de passe est exclu du `Debug` (masquage manuel), jamais loggé.
**Fichiers** : `src/config.rs`
**Dépend de** : aucune
**Critère d'acceptation** : Démarrage avec `EMAIL_PROVIDER=smtp` sans `SMTP_HOST` échoue avec un message explicite. `EMAIL_PROVIDER=stub` démarre sans clés SMTP. Test unitaire : le `Debug` de `AppConfig` ne contient pas le mot de passe.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-02-03 Nouvelles variantes AppError et mapping HTTP

**Description** : Ajouter à `AppError` les variantes `CampaignNotFound`, `InvitationInvalid`, `CampaignClosed`, `AlreadyResponded`, `InviteCountInvalid(usize)`, `ExtendedAuditQuotaReached`, `SmtpSend(String)` avec messages FR sans em dash. Implémenter le mapping HTTP : 404, 410, 409, 400, 409, 409 respectivement. `SmtpSend` n'est jamais converti en réponse HTTP (tracé `error!`, graceful degradation). Arbitrer la fusion éventuelle avec `EmailSend` de la spec 03.
**Fichiers** : `src/error.rs`
**Dépend de** : aucune
**Critère d'acceptation** : Test unitaire : chaque variante produit le bon code HTTP via `IntoResponse`. `SmtpSend` n'expose pas de réponse HTTP. `cargo build` passe.
**Effort estimé** : ~35 min

- [ ] Réalisée

---

### T-02-04 SmtpProvider via lettre

**Description** : Ajouter `lettre` 0.11 (features `tokio1-rustls-tls`, `builder`, `smtp-transport`, sans défaut). Implémenter `SmtpProvider` derrière le trait `EmailProvider` de la spec 03 : `AsyncSmtpTransport<Tokio1Executor>` construit une fois et cloné, choix STARTTLS (587) vs TLS implicite (465) selon `SMTP_PORT`, TLS toujours actif via rustls. Envoi enveloppé dans `tokio::time::timeout(3s)`, échec retourné en `SmtpSend`, tracé `error!`. Conserver `StubProvider`. Sélection du provider depuis `AppConfig`.
**Fichiers** : `src/email/provider.rs`, `Cargo.toml`
**Dépend de** : T-02-02, T-02-03 ; prérequis spec 03 (trait `EmailProvider`, module `email/`)
**Critère d'acceptation** : Test unitaire : `SmtpProvider` se construit en mode STARTTLS sur 587 et TLS implicite sur 465. `StubProvider` reste utilisable en CI. `cargo build` avec lettre passe sans tirer native-tls.
**Effort estimé** : ~50 min

- [ ] Réalisée

---

### T-02-05 Structs de domaine et accès base

**Description** : Créer `src/extended/{mod.rs, campaign.rs, invitation.rs, response.rs}` avec les structs `Campaign`, `CampaignState`, `Invitation`, `Role`, `ExtendedResponse` du plan et les fonctions d'accès SQLx de base (insert, lecture par id, lecture des réponses par campagne, comptage par rôle, marquage `responded_at`). `Role` derive Serialize/Deserialize en lowercase. Pas encore de logique métier (création orchestrée en T-02-08).
**Fichiers** : `src/extended/mod.rs`, `src/extended/campaign.rs`, `src/extended/invitation.rs`, `src/extended/response.rs`
**Dépend de** : T-02-01
**Critère d'acceptation** : Test d'intégration sur DB de test : insertion d'une campagne, d'invitations et de réponses, relecture cohérente, comptage par rôle correct. `cargo test` passe.
**Effort estimé** : ~50 min

- [ ] Réalisée

---

### T-02-06 Questionnaire invité raccourci (constante figée)

**Description** : Créer `src/extended/questionnaire.rs` exposant `INVITEE_QUESTIONS: [InviteeQuestion; 6]` dérivée du questionnaire solo (Q3, Q4, Q7, Q9, Q11 + 1 champ libre 160 caractères), mappée aux dimensions Stratégie/Talent/Culture. Les 5 premières réutilisent les enums de réponse solo, la 6e est un champ libre pour les verbatims. Le scoring d'une réponse réutilise `scoring::dimensions`.
**Fichiers** : `src/extended/questionnaire.rs`
**Dépend de** : T-02-05
**Critère d'acceptation** : Test unitaire : la constante contient exactement 6 questions, dont une libre, mappées à Stratégie/Talent/Culture, et chaque question non libre référence un identifiant de question solo valide. Couvre AC #4.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-02-07 Anti-abus 1 audit étendu par SIREN / 6 mois

**Description** : Créer `src/extended/antiabuse.rs` avec `can_create_extended(db, siren, now) -> AppResult<bool>` qui renvoie false s'il existe une campagne pour ce SIREN avec `opened_at` dans les 6 derniers mois. Le `now` est injecté pour la testabilité.
**Fichiers** : `src/extended/antiabuse.rs`
**Dépend de** : T-02-05
**Critère d'acceptation** : Test unitaire sur DB de test : campagne ouverte il y a 5 mois => false, il y a 7 mois => true. Couvre l'anti-abus de la spec.
**Effort estimé** : ~30 min

- [ ] Réalisée

---

### T-02-08 Création de campagne et lot d'invitations

**Description** : Implémenter `create_from_assessment(db, assessment_id, commissioner_email, invites, locale) -> AppResult<Campaign>` qui vérifie l'anti-abus (sinon `ExtendedAuditQuotaReached`), borne le lot entre 3 et 8 (sinon `InviteCountInvalid`), crée la campagne en état `open` et les invitations avec token UUID v4 non devinable et rôle attendu. Lecture du SIREN depuis `assessment`.
**Fichiers** : `src/extended/campaign.rs`, `src/extended/invitation.rs`
**Dépend de** : T-02-05, T-02-07
**Critère d'acceptation** : Test d'intégration : 4 invités => 1 campagne + 4 invitations en état `open`, tokens uniques et non séquentiels. 2 invités => `InviteCountInvalid`. SIREN déjà utilisé < 6 mois => `ExtendedAuditQuotaReached`. Couvre AC #2, #3.
**Effort estimé** : ~50 min

- [ ] Réalisée

---

### T-02-09 Règle de clôture should_close et transition d'état

**Description** : Créer `src/extended/trigger.rs` avec la fonction pure `should_close(responses_by_role, opened_at, now) -> bool` (au moins 3 réponses OU 7 jours écoulés, `now` injecté) et la transition `open -> closed` en base.
**Fichiers** : `src/extended/trigger.rs`
**Dépend de** : T-02-05
**Critère d'acceptation** : Test unitaire (table de cas) : 2 réponses à J+1 => false ; 3 réponses à J+1 => true ; 0 réponse à J+6 => false ; 0 réponse à J+7 => true. Bornes exactes vérifiées. Couvre AC #7.
**Effort estimé** : ~35 min

- [ ] Réalisée

---

### T-02-10 Scoring de consensus

**Description** : Créer `src/extended/consensus.rs` avec `compute_consensus(&[ExtendedResponse]) -> ConsensusReport` : moyenne et écart-type par dimension (calcul manuel), heatmap 6 dimensions x 4 profils (dimensions non couvertes remplies depuis le score solo et marquées), top 3 zones de friction (écart Decideur vs terrain en valeur absolue), `low_sample_warning` si répondants <= 3 (`MIN_ROBUST_SAMPLE = 4`). Fonctions pures, sans I/O, citer `SCORING.md`.
**Fichiers** : `src/extended/consensus.rs`
**Dépend de** : T-02-05, T-02-06
**Critère d'acceptation** : Tests unitaires : trois 80 => std_dev 0 ; 60/80/100 => std_dev calculé à la main ; Decideur 90 / terrain 50 => cette dimension en tête des frictions ; n<=3 => `low_sample_warning` true. Couvre AC #8 et le risque qualité.
**Effort estimé** : ~50 min

- [ ] Réalisée

---

### T-02-11 Extraction et anonymisation des verbatims

**Description** : Créer `src/extended/verbatim.rs` qui extrait 3 à 6 citations des champs libres, les associe au rôle uniquement, et filtre les marqueurs nominatifs évidents (pas de NLP). Champ borné à 160 caractères.
**Fichiers** : `src/extended/verbatim.rs`
**Dépend de** : T-02-05
**Critère d'acceptation** : Test unitaire : extraction de 3 à 6 citations, association au rôle. Property-test : un email injecté dans un champ libre n'apparaît pas dans le verbatim publié.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-02-12 Purge RGPD à J+30

**Description** : Créer `src/extended/purge.rs` avec `purge_due(db, now) -> AppResult<u64>` qui, pour toute campagne `state='report_sent'` dont `report_sent_at < now - 30 jours`, met à NULL `invitation.token`, `invitation.invitee_email`, `campaign.commissioner_email`, passe `state='purged'` et pose `purged_at`. Les `extended_response` sont conservées. Idempotent.
**Fichiers** : `src/extended/purge.rs`
**Dépend de** : T-02-05
**Critère d'acceptation** : Test sur DB : campagne `report_sent` à J+31 => emails/token NULL, `state='purged'`, réponses intactes. Campagne à J+29 non touchée. Deux passes => même résultat (idempotence). Couvre AC #5, #9.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-02-13 Scheduler périodique Tokio

**Description** : Créer `src/scheduler/mod.rs` avec `run(state)` : boucle `tokio::time::interval(SCHEDULER_INTERVAL_SECS)` qui clôt les campagnes dues (trigger), génère et envoie les rapports des campagnes `closed` (render PDF étendu + token + email, `report_sent_at` posé seulement si envoi réussi), puis appelle `purge_due`. Lancement par `tokio::spawn` dans `main.rs` au démarrage.
**Fichiers** : `src/scheduler/mod.rs`, `src/main.rs`
**Dépend de** : T-02-09, T-02-12, T-02-15
**Critère d'acceptation** : Test d'intégration avec intervalle court : campagne avec `opened_at` à J-8 et 0 réponse => le tick la passe `closed` puis `report_sent`, `StubProvider` reçoit 1 email. Si l'envoi échoue, `report_sent_at` reste NULL et est retenté. Couvre AC #7.
**Effort estimé** : ~50 min

- [ ] Réalisée

---

### T-02-14 Carte de chaleur 6x4 en SVG

**Description** : Créer `src/report/extended_charts.rs` avec `heatmap_svg(&Heatmap6x4) -> String` via `plotters` (déjà présent), produisant un SVG embarquable, cohérent avec les conventions actuelles de `charts.rs`. La heatmap suit la palette claire `ChartTheme::light_paper()` : fond papier `#F4EEE4`, libellés en encre `#1E1815`, `FONT_FAMILY = "DM Sans"`. L'intensité des écarts est rendue par un dégradé de bordeaux (du papier pâle ou bordeaux clair `#D89AA6` pour un écart faible vers le bordeaux profond `#4E1722` pour un écart fort), sur l'accent signature `#7A2436`. Aucune couleur en dur hors de la palette du design system, pas de gold/blue/yellow, pas d'em dash ni d'emoji dans les libellés.
**Fichiers** : `src/report/extended_charts.rs`
**Dépend de** : T-02-10 ; prérequis spec 03 (pattern de génération SVG plotters, `ChartTheme::light_paper`)
**Critère d'acceptation** : Test unitaire : `heatmap_svg` sur une matrice fixture produit un SVG valide contenant les 6 libellés de dimension et 4 libellés de profil. Le SVG contient le fond papier `#F4EEE4` et au moins une teinte de bordeaux pour l'intensité, et ne contient aucune couleur de l'ancien thème (pas de `#C9A961`, pas de fond encre `#0E0F13`). Couvre une partie d'AC #8.
**Effort estimé** : ~45 min

- [ ] Réalisée

---

### T-02-15 Rapport étendu : données et rendu PDF

**Description** : Créer `src/report/extended_data.rs` (`ExtendedReportData` embarquant le `ReportData` solo, dont ses champs racine `company` (spec 10) et `data_sources` (spec 06), conservés ; plus `consensus`, `verbatims`, plan ajusté), les templates Typst `consensus.typ`, `heatmap.typ`, `friction.typ`, `verbatims.typ` dans `templates/report/sections/`, et `render_extended_pdf` dans `src/report/pdf.rs` réutilisant le `TypstWorld`. Les nouvelles sections réutilisent le thème actuel "Editorial ivoire et bordeaux" (`theme.typ`, `components`, helpers `section-title`/`subsection-title`/`caption-text`/`pill`/`rule-accent`, polices Instrument Serif + DM Sans) et n'emploient que ses jetons (`bordeaux`, `ink`, `ink-soft`, `paper`, `paper-warm`, `muted`, `hairline`...). Aucune couleur en dur, aucun ancien jeton gold/blue/yellow, pas de retour au fond encre par défaut. Le `report.typ` reçoit un drapeau `data.extended` déclenchant les sections additionnelles, insérées dans l'ordre existant (cover, sections solo, sections étendues, data_provenance, methodology) sans casser la pagination. Rendu en `spawn_blocking`.
**Fichiers** : `src/report/extended_data.rs`, `src/report/pdf.rs`, `templates/report/sections/consensus.typ`, `templates/report/sections/heatmap.typ`, `templates/report/sections/friction.typ`, `templates/report/sections/verbatims.typ`, `templates/report/report.typ`
**Dépend de** : T-02-10, T-02-11, T-02-14 ; prérequis spec 03 (`report::pdf`, `TypstWorld`, `report.typ`, `theme.typ`, `report::token`)
**Critère d'acceptation** : Test d'intégration : sur un `ExtendedReportData` fixture, `render_extended_pdf` produit un PDF où `lopdf` retrouve les sections consensus, heatmap, friction et au moins un verbatim, en plus des sections solo (dont la couverture `company` et la provenance). Le rendu utilise les jetons du thème actuel et aucun ancien gold/blue. La pagination du rapport solo n'est pas dégradée (non régression). Aucun em dash ni emoji, aucune chaîne email canary. Couvre AC #8.
**Effort estimé** : ~55 min

- [ ] Réalisée

---

### T-02-16 Locales et emails d'invitation bilingues

**Description** : Ajouter la section `[extended]` à `locales/fr.toml` et `locales/en.toml` (libellés des pages, du questionnaire invité, des sections de rapport et des messages d'erreur). Créer les templates email d'invitation FR et EN (`.html.askama` + `.txt.askama`). Pas de mélange FR/EN, pas d'em dash ni d'emoji.
**Fichiers** : `locales/fr.toml`, `locales/en.toml`, `templates/email/fr/invitation.html.askama`, `templates/email/fr/invitation.txt.askama`, `templates/email/en/invitation.html.askama`, `templates/email/en/invitation.txt.askama`
**Dépend de** : aucune ; prérequis spec 03 (`i18n/`, `Catalog`)
**Critère d'acceptation** : Test : le `Catalog` charge la section `[extended]` dans les deux langues sans clé manquante. Rendu d'un email d'invitation FR et EN sans clé non résolue. Aucun em dash ni emoji.
**Effort estimé** : ~40 min

- [ ] Réalisée

---

### T-02-17 Routes et handlers de l'audit étendu

**Description** : Créer `src/routes/extended.rs` avec les handlers : `GET /audit/:id/extend` (proposition), `GET /audit/:id/extend/compose` (formulaire), `POST /audit/:id/extend` (création + envoi invitations, clôture opportuniste différée non incluse ici), `GET /invite/:token` (questionnaire une page, 404/410), `POST /invite/:token` (soumission, clôture opportuniste si seuil atteint, refus double soumission), `GET /invite/:token/thanks`, `GET /campaign/:id/tracking` (compteur par rôle, sans réponses individuelles). Créer les templates `templates/extended/{fr,en}/*.html`. Câbler dans `src/routes/mod.rs` et ajouter le lien vers `/audit/:id/extend` dans `templates/results.html`.
**Fichiers** : `src/routes/extended.rs`, `src/routes/mod.rs`, `templates/extended/fr/{propose,compose,invitee,thanks,tracking}.html`, `templates/extended/en/{propose,compose,invitee,thanks,tracking}.html`, `templates/results.html`
**Dépend de** : T-02-04, T-02-06, T-02-08, T-02-16
**Critère d'acceptation** : `GET /audit/:id/extend` => 200 page de proposition. `POST` valide => campagne créée et `StubProvider` reçoit les emails d'invitation. `GET /invite/:token-valide` => 200 formulaire une page. `POST` puis re-`POST` même token => 409. Token inconnu => 404, campagne close => 410. `GET /campaign/:id/tracking` => compteur par rôle sans réponse individuelle. Couvre AC #1, #2, #3, #4, #6.
**Effort estimé** : ~55 min

- [ ] Réalisée

---

### T-02-18 Tests end-to-end et graceful degradation

**Description** : Écrire les tests d'intégration de bout en bout non déjà couverts : clôture par volume (3 réponses => transition opportuniste `closed`, tick scheduler => rapport généré, 1 email commanditaire, `state='report_sent'`), graceful degradation SMTP (`FailingProvider` => parcours 200, `error!` émis, campagne exploitable, rapport retenté au tick suivant), et assertion d'absence de réponses individuelles sur la page de suivi.
**Fichiers** : `tests/extended_e2e.rs`
**Dépend de** : T-02-13, T-02-17
**Critère d'acceptation** : `cargo test` : tous les scénarios passent. Aucun email réel envoyé (`EMAIL_PROVIDER=stub`). La capture `tracing-test` confirme l'`error!` SMTP sans interruption du parcours. Couvre AC #7, #8 et la robustesse.
**Effort estimé** : ~55 min

- [ ] Réalisée

---

## Suite

Pour démarrer l'implémentation, lancer `/implement T-02-01` dans Claude Code.
