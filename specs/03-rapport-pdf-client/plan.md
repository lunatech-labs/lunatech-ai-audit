# Plan : Rapport PDF client marqué Lunatech

**Spec** : `specs/03-rapport-pdf-client/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Architecture

Le module `src/report/` existe déjà avec une ébauche (`pdf.rs`, `charts.rs`). On le complète pour passer d'un squelette à une génération PDF de bout en bout. La route `GET /audit/:id/report.pdf` existe également (`routes/report.rs::download_pdf`) mais elle appelle un `pdf::build` synchrone non implémenté. On la refait async, avec validation d'état (audit terminé) et headers HTTP propres.

En complément, on ajoute deux briques nouvelles pour couvrir les AC 18 à 21 :

1. Un module `src/email/` qui encapsule la composition et l'envoi du mail de fin d'audit (expéditeur Lunatech, sujet, corps HTML + texte, lien tokenisé).
2. Une route publique `GET /rapport/:token` qui résout le token vers un audit, vérifie l'expiration, et délègue à la même fonction de rendu PDF que la route authentifiée. La route authentifiée `GET /audit/:id/report.pdf` reste inchangée pour le téléchargement direct depuis la page de résultats.

Une troisième brique transverse couvre les AC 29 à 33 : un module `src/i18n/` minimal expose l'enum `Locale`, charge les chaînes FR et EN au démarrage et fournit un extracteur Axum qui résout la langue pour chaque requête. Toute la pile (templates Typst, libellés `plotters`, templates Askama emails, page de résultats, headers HTTP) consomme cette résolution. Voir la section dédiée "Internationalisation FR + EN" plus bas.

## Internationalisation FR + EN

Cette section pose la stratégie globale i18n avant que les sections suivantes en répercutent les implications (modèle de données, routes, templates, email, tests). Le français reste la langue par défaut.

### Choix du système de chaînes

| Option | Avantages | Inconvénients | Verdict |
|---|---|---|---|
| `fluent-rs` (Mozilla, ICU MessageFormat) | Gestion fine des pluriels, formats date, fallback robuste | Surface API large, fichiers `.ftl` à apprendre, intégration Typst non triviale (le Fluent reste côté Rust, Typst recevrait la chaîne résolue) | Écarté pour la V1, complexité supérieure aux besoins |
| `rust-i18n` (macro + YAML) | Macro `t!()` ergonomique, lookup `O(1)`, fichiers YAML lisibles | Macros opaques en review, fonctionne en runtime via `set_locale` global qui complique les tests parallèles, valeur ajoutée mince pour 2 langues sans pluriels | Écarté |
| Système maison clés-valeurs (TOML par locale + `HashMap<&'static str, &'static str>` en `OnceLock`) | Lecture triviale par tout le code Rust, sérialisable directement dans le payload JSON Typst, zéro magie, testable sans état global | Pas de pluralisation native, mais le contenu V1 n'en a pas besoin (chiffres explicites, libellés fixes) | **Retenu** |

Retenu : **système maison** très simple. Deux fichiers TOML statiques (`locales/fr.toml`, `locales/en.toml`) chargés via `include_str!` au démarrage et parsés une fois dans un `OnceLock<Catalog>`. Justification : la morphologie est faible (pas de pluriels variables, pas de genre, libellés courts et stables, dates formatées via `time::format_description`), la lecture par Typst se fait par injection dans le payload JSON déjà en place, la lecture par Askama se fait via un helper passé au contexte. Aucune nouvelle dépendance lourde, aucune macro opaque, aucun état global mutable, tests parallèles sans risque.

Si un besoin de pluralisation émerge en V2 (par exemple pour un compteur dynamique), on basculera vers `fluent-rs` sans casser l'API d'appel grâce à l'indirection via la struct `Catalog`.

### Type Rust pour la langue

```rust
/// Langue d'affichage du rapport, de l'email et de l'UI.
/// FR par défaut. EN ajoutée en V1. Autres langues (NL, DE, ES) reportées V2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    Fr,
    En,
}

impl Locale {
    pub fn as_str(&self) -> &'static str { match self { Locale::Fr => "fr", Locale::En => "en" } }
    pub fn default() -> Self { Locale::Fr }
}

impl std::fmt::Display for Locale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.as_str()) }
}

impl std::str::FromStr for Locale {
    type Err = AppError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "fr" | "fr-fr" | "fr-be" | "fr-ca" => Ok(Locale::Fr),
            "en" | "en-us" | "en-gb" => Ok(Locale::En),
            _ => Err(AppError::LocaleInvalid(s.to_string())),
        }
    }
}
```

Aucune string libre transportée. La langue est typée bout en bout. `serde::Deserialize` permet de la lire depuis un formulaire ou un cookie de session sans plomberie supplémentaire.

### Stockage et organisation des chaînes

Un fichier par langue, **pas un fichier par module**, pour faciliter la relecture marketing globale et garantir que les deux langues ont strictement les mêmes clés (AC #31).

```
locales/
├── fr.toml
└── en.toml
```

Structure des fichiers, sections plates pour rester lisibles :

```toml
# locales/fr.toml
[report]
title = "Audit AI Readiness"
cover_subtitle = "Diagnostic de maturité AI"
section_score = "Score global"
section_radar = "Maturité par dimension"
section_benchmark = "Comparaison sectorielle"
section_perception = "Gap de perception"
section_strengths = "Forces"
section_gaps = "Écarts à combler"
section_plan = "Plan d'action 30 60 90 jours"
section_cta = "Prochaines étapes avec Lunatech"
section_methodology = "Méthodologie et sources"
footer_reference = "Référence"
footer_page = "Page"

[report.dimensions]
strategy = "Stratégie"
data = "Données"
infrastructure = "Infrastructure"
talent = "Talents"
governance = "Gouvernance"
culture = "Culture"

[report.aicam]
level_0 = "Ad-hoc"
level_1 = "Initial"
level_2 = "Reproductible"
level_3 = "Défini"
level_4 = "Optimisé"

[report.effort]
low = "faible"
medium = "moyen"
high = "élevé"

[report.perception]
zone_overrating = "surévaluation"
zone_coherence = "cohérence"
zone_underrating = "sous-évaluation"

[email]
subject = "Votre rapport AI Readiness {reference}"
greeting = "Bonjour,"
intro = "Votre audit AI Readiness est prêt."
cta = "Télécharger le rapport"
expires = "Lien valable 30 jours, jusqu'au {date}."
signature = "L'équipe Lunatech AI Audit"

[results_page]
title = "Vos résultats"
language_selector_label = "Langue du rapport"
language_option_fr = "Français"
language_option_en = "English"
download_button = "Télécharger le rapport"
```

Pendant le démarrage, un test invariant vérifie que `fr.toml` et `en.toml` ont strictement le **même ensemble de clés**. Toute clé manquante provoque un échec démarrage avec message clair, ce qui élimine la classe d'erreur "fallback silencieux vers FR" en EN.

Sources de vérité pour les libellés :

- **Dimensions Cisco** : noms canoniques de Cisco AI Readiness Index 2025 (Strategy, Data, Infrastructure, Talent, Governance, Culture). Confirmé pour la version EN.
- **Niveaux AI-CAM** : libellés EN canoniques de Bruton et al. 2023 : `Ad-hoc`, `Initial`, `Reproducible`, `Defined`, `Optimized`. La forme française `Reproductible` traduit `Reproducible`, et `Défini` traduit `Defined`. Confirmé.
- **Effort** : FR `faible/moyen/élevé`, EN `low/medium/high`. Pas d'autre nuance V1.

### Chargement et accès

```rust
pub struct Catalog {
    fr: Strings,
    en: Strings,
}

impl Catalog {
    /// Chargé une seule fois au démarrage via include_str! + toml::from_str.
    pub fn global() -> &'static Catalog { /* OnceLock */ }
    pub fn get(&self, locale: Locale) -> &Strings { match locale { Locale::Fr => &self.fr, Locale::En => &self.en } }
}

pub struct Strings { /* champs typés correspondant aux sections TOML */ }
```

`Strings` est une struct typée (pas un `HashMap<String, String>`) pour bénéficier du type-check à la compilation : ajouter une clé dans le code sans mettre à jour le TOML échoue à `cargo build`. Le parsing TOML utilise `serde` avec `#[serde(deny_unknown_fields)]` pour détecter les clés orphelines.

### Lecture par Typst

Mécanisme déjà existant : le `World` Typst sert un fichier virtuel `/data.json` construit en Rust à partir de `serde_json::to_value(&report_data)`. On y ajoute un nœud `strings` qui contient l'intégralité de `Strings` pour la locale du rendu courant, ainsi qu'un nœud `locale` valant `"fr"` ou `"en"`.

```rust
let payload = serde_json::json!({
    "report":   report_data,
    "strings":  catalog.get(locale),
    "locale":   locale,
    "contact_email": cfg.lunatech_contact_email,
});
```

Côté Typst, l'accès devient `#let s = json("/data.json").strings`, puis `#s.report.section_score`. Pas de chaîne en dur dans les `.typ`, hors quelques marqueurs structurels (espaces, ponctuation, format de nombres). Justification : le template Typst reste un fichier statique reviewable, et toute traduction se fait dans les TOML sans toucher Typst.

Aucun mécanisme i18n séparé côté Typst (pas de `#import "i18n.typ"`). Toute la résolution se fait côté Rust avant compilation, ce qui simplifie le test de non régression "aucun mot FR dans le rendu EN".

### Lecture par `plotters`

Les libellés du radar (6 axes) et des barres de comparaison sectorielle sont passés au constructeur du chart en paramètre. Signature mise à jour :

```rust
pub fn radar_svg(scores: &DimensionScores, labels: &DimensionLabels) -> String;
pub fn benchmark_bars_svg(rows: &[BenchmarkRow], labels: &BenchmarkLabels) -> String;
```

`DimensionLabels` et `BenchmarkLabels` sont de simples structs `&'static str` construites depuis `Catalog::get(locale).report.dimensions` (et les libellés de légende). Pas de lookup runtime dans la boucle de dessin, tout est résolu en amont. Couvre la contrainte "étiquettes des graphiques `plotters` paramétrées par langue".

### Lecture par Askama (emails)

Deux options ont été comparées :

| Option | Avantages | Inconvénients | Verdict |
|---|---|---|---|
| Deux jeux de templates `templates/email/fr/` et `templates/email/en/` | Lisibilité maximale pour reviewer marketing, pas de plomberie de chaînes par template | Légère duplication structurelle | **Retenu** |
| Un seul template paramétré par `Strings` injectées dans le contexte | DRY structurel | Templates moins lisibles, frontières floues entre copy et HTML, friction sur revue marketing | Écarté |

Retenu : **un dossier par langue**. La structure HTML/texte reste identique (tests vérifient la parité de structure), seules les chaînes diffèrent. L'orchestrateur sélectionne le template selon la locale figée pour cet envoi.

```
templates/email/
├── fr/
│   ├── report_link.html.askama
│   └── report_link.txt.askama
└── en/
    ├── report_link.html.askama
    └── report_link.txt.askama
```

Le sujet du message n'est pas dans un template Askama (trop court pour justifier un fichier), il est résolu en Rust depuis `Catalog::get(locale).email.subject` avec interpolation du numéro de référence.

### Détection et persistance de la langue

Résolution initiale, ordre confirmé conforme à l'AC #30 :

```
session côté serveur (clé "locale")
        > entête HTTP Accept-Language
        > Locale::Fr (défaut)
```

Source de vérité côté serveur : **session signée** (cookie de session déjà en place via `tower-sessions` ou équivalent). Un changement de langue via le sélecteur écrit la nouvelle valeur en session, pas dans la base. Raison : le choix peut évoluer pendant la visite, il n'a pas vocation à survivre à un changement de navigateur, et il ne dépend pas du compte (pas d'auth client en V1).

En complément, la langue **figée au moment de l'envoi de l'email** est persistée en base aux côtés du token (colonne `report_token_locale`), pour que le lien tokenisé serve toujours le PDF dans la langue d'origine (AC #33), même si l'utilisateur change de langue ultérieurement dans son navigateur.

La table `assessment` ne porte donc pas de colonne `preferred_language` générique. La langue n'est jamais associée à un audit en tant que tel, uniquement à un envoi tokenisé. Décision conforme au principe "pas d'over-engineering".

| Option | Justification |
|---|---|
| Colonne `assessment.preferred_language` | Rejetée. La langue n'est pas un attribut de l'audit, elle est un attribut de la requête et du lien tokenisé. |
| Colonne `report_token_locale` à côté du token | **Retenue**. Fige la langue de l'email au moment de l'envoi (AC #33). |
| Session côté serveur | **Retenue** pour la résolution requête par requête (AC #29 et #30). |
| Cookie en clair côté client | Écarté. Moins sûr, plus de plomberie, pas d'intérêt pour 2 langues. |

### Extracteur Axum dédié

```rust
/// Extrait la locale résolue pour la requête courante.
/// Ordre : session > Accept-Language > Locale::Fr.
pub struct LocaleExt(pub Locale);

#[axum::async_trait]
impl<S> axum::extract::FromRequestParts<S> for LocaleExt
where S: Send + Sync,
{
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(parts: &mut http::request::Parts, _state: &S)
        -> Result<Self, Self::Rejection>
    { /* résolution session puis Accept-Language puis défaut */ }
}
```

Chaque handler qui doit rendre un contenu localisé prend `LocaleExt` en paramètre. L'extracteur ne peut pas échouer (toujours un défaut), donc `Infallible`. Pour la route tokenisée `/rapport/:token`, on **ignore** l'extracteur et on lit la locale depuis `report_token_locale` en DB (AC #33).

### Routes et stratégie d'URL

Comparaison :

| Stratégie | Avantages | Inconvénients | Verdict |
|---|---|---|---|
| Path prefix `/fr/...`, `/en/...` | Indexable, partageable par URL | Double la table de routage, le sélecteur de langue doit réécrire le path en cours, friction sur HTMX et formulaires | Écarté |
| Query string `?lang=en` | Simple à toggler | Pollution des URLs, risque d'oubli dans les liens internes, ne s'applique pas aux POSTs | Écarté |
| Session côté serveur, URL inchangée | URLs propres, un seul chemin par ressource, switching trivial via POST `/preferences/locale`, conforme à l'expérience monolangue actuelle | Pas d'URL canonique par langue (acceptable, le PDF tokenisé en a une de fait) | **Retenu** |

Retenu : **résolution côté serveur via session**, URLs publiques inchangées. Le sélecteur de langue est un formulaire HTMX `POST /preferences/locale` avec champ `locale=fr|en`, qui met à jour la session et renvoie une redirection 303 vers la page d'origine (header `Referer` ou champ caché `redirect_to`).

PDF authentifié : **un seul endpoint** `GET /audit/:id/report.pdf`, qui résout la langue via l'extracteur `LocaleExt` (session côté serveur). Pas de variante `/audit/:id/report.en.pdf`, pas de query string. Argument : le PDF authentifié reflète l'état courant de la session, conforme à AC #29 (le sélecteur met à jour la session et le téléchargement suivant en hérite). Le nom de fichier renvoyé varie selon la langue résolue (AC #32).

PDF tokenisé : **un seul endpoint** `GET /rapport/:token` qui lit la locale depuis `report_token_locale` en DB. La langue d'origine est figée pour la durée de vie du lien (AC #33).

### Métadonnées Typst localisées

`set document(title: ..., author: ..., keywords: ...)` est paramétré par locale :

- `title` = `Catalog::get(locale).report.title + " " + reference` (par exemple `Audit AI Readiness LUNA-...` en FR, `AI Readiness Audit LUNA-...` en EN).
- `author` = `"Lunatech"` invariant, dans les deux langues.
- `keywords` = tableau localisé (`["AI Readiness", "Lunatech", "Audit"]`, `keywords` reste identique en EN puisque les termes sont déjà anglo-techniques et internationalement compris). Décision : `keywords` invariant entre FR et EN, pas de duplication.

### Nom de fichier dynamique

Conforme à AC #32 :

```
locale = Fr  ->  rapport-LUNA-YYYYMMDD-XXXXXX.pdf
locale = En  ->  report-LUNA-YYYYMMDD-XXXXXX.pdf
```

Le préfixe `rapport` / `report` est résolu via `Catalog::get(locale).filename_prefix`. Le reste du nom est invariant (le numéro de référence est une chaîne pure ASCII, déjà sûre). `Content-Disposition: attachment; filename="<nom>"` sur la route authentifiée, `inline` sur la route tokenisée.

### Sélecteur de langue côté UI

Sur la page de résultats, un sélecteur visible (deux boutons ou un toggle) au format HTMX :

```
<form hx-post="/preferences/locale" hx-swap="none">
  <input type="hidden" name="redirect_to" value="/audit/:id/result"/>
  <button name="locale" value="fr" aria-pressed="...">Français</button>
  <button name="locale" value="en" aria-pressed="...">English</button>
</form>
```

L'état actif (`aria-pressed="true"`) reflète la locale résolue. Après le POST, la page se recharge dans la nouvelle langue. Couvre AC #29.

### Invariant "aucun mélange FR/EN dans un même rendu"

Garanti en trois couches :

1. Une seule `Locale` est résolue par requête, propagée à tous les modules (Typst, plotters, Askama).
2. `Strings` est une struct figée, on ne mélange jamais deux locales dans un appel de rendu.
3. Tests canary (voir section Tests) qui scannent le PDF rendu et l'email pour interdire les mots-déclencheurs de l'autre langue.

Le moteur de rendu est Typst, embarqué via la crate `typst` 0.11 (déjà dans `Cargo.toml`). Aucun appel à un binaire système n'est nécessaire. Le radar 6 dimensions et la barre comparative sont générés en SVG par `plotters` (déjà dans `Cargo.toml`), puis embarqués dans le document Typst sous forme d'images SVG. Cela isole la responsabilité du dessin de la mise en page et évite de dépendre des extensions `cetz`/`plot` côté Typst (qui complexifient le packaging des packages Typst en environnement offline).

```
src/
├── error.rs                          (modifié : nouvelles variantes dont LocaleInvalid)
├── config.rs                         (modifié : nouvelles clés email + base_url)
├── i18n/
│   ├── mod.rs                        (nouveau : Locale, Catalog, accès statique)
│   ├── catalog.rs                    (nouveau : Strings + parsing TOML + invariant clés)
│   └── extractor.rs                  (nouveau : LocaleExt Axum + résolution Accept-Language)
├── report/
│   ├── mod.rs                        (modifié : re-export ReportData et build_pdf)
│   ├── data.rs                       (nouveau : ReportData + assembly)
│   ├── pdf.rs                        (réécrit : pipeline Typst -> bytes, payload localisé)
│   ├── typst_world.rs                (nouveau : impl typst::World, sélection template par locale)
│   ├── charts.rs                     (réécrit : SVG radar + barres benchmark, labels paramétrés)
│   ├── plan.rs                       (nouveau : extraction du plan 30-60-90 typé)
│   ├── perception.rs                 (nouveau : PerceptionZone + libellés bilingues + sources)
│   ├── reference.rs                  (nouveau : AuditReference + fonction pure de dérivation)
│   ├── strings.rs                    (nouveau : sanitisation em dash et emoji, helpers communs)
│   ├── filename.rs                   (nouveau : compose le nom de fichier selon Locale)
│   └── token.rs                      (nouveau : génération et parsing du token de partage)
├── email/
│   ├── mod.rs                        (nouveau : API publique send_report_link, prend Locale)
│   ├── provider.rs                   (nouveau : trait EmailProvider + impl Resend + Stub)
│   └── templates.rs                  (nouveau : rendu HTML + texte via Askama, par locale)
├── routes/
│   ├── report.rs                     (modifié : download_pdf async + LocaleExt + nom de fichier localisé)
│   ├── public_report.rs              (nouveau : GET /rapport/:token, lit report_token_locale)
│   ├── preferences.rs                (nouveau : POST /preferences/locale, met à jour session)
│   └── results.rs                    (modifié : sélecteur de langue HTMX, libellés via Catalog)
└── scoring/
    └── benchmark.rs                  (modifié : helper percentile + sample_size)

locales/
├── fr.toml                           (nouveau : catalogue FR complet)
└── en.toml                           (nouveau : catalogue EN complet)

templates/
├── report/
│   ├── report.typ                    (nouveau : template principal Typst, libellés via data.strings)
│   ├── cover.typ                     (nouveau : page de garde)
│   ├── perception.typ                (nouveau : section Gap de perception)
│   ├── cta.typ                       (nouveau : demi-page "Prochaines étapes avec Lunatech")
│   ├── methodology.typ               (nouveau : section sources)
│   └── styles.typ                    (nouveau : couleurs, polices, helpers)
├── email/
│   ├── fr/
│   │   ├── report_link.html.askama   (nouveau : version HTML FR)
│   │   └── report_link.txt.askama    (nouveau : version texte FR)
│   └── en/
│       ├── report_link.html.askama   (nouveau : version HTML EN)
│       └── report_link.txt.askama    (nouveau : version texte EN)
└── public_report/
    ├── fr/
    │   ├── expired.html              (nouveau : page FR si lien expiré)
    │   └── not_found.html            (nouveau : page FR si token inconnu)
    └── en/
        ├── expired.html              (nouveau : page EN si lien expiré)
        └── not_found.html            (nouveau : page EN si token inconnu)

static/report/
├── lunatech-logo.svg                 (nouveau : logo vectoriel)
└── fonts/
    ├── Inter-Regular.ttf             (nouveau : embarqué)
    ├── Inter-Medium.ttf
    ├── Inter-SemiBold.ttf
    └── Inter-Bold.ttf

migrations/
└── 2026XXXXXX_add_report_token_to_assessment.sql   (nouveau, inclut report_token_locale)
```

Note : le dossier `templates/report/` n'est pas dupliqué par langue. Les libellés sont injectés via le payload `data.json` (`data.strings.*`) que lit le template Typst. Cette stratégie évite la divergence structurelle entre FR et EN (AC #31) en gardant un seul squelette de mise en page.

### Sous-modules en détail

- `report::data` construit `ReportData` à partir d'un `Assessment` chargé et de `Score`. Pure fonction, pas d'I/O. Renseigne aussi le bloc `PerceptionSummary` (score_self, score_externes, gap_perception, zone dérivée).
- `report::perception` expose l'enum `PerceptionZone`, la fonction pure `zone_from_gap(gap: i16) -> PerceptionZone`, les libellés FR pédagogiques (intro, méthode de calcul, interprétation par zone, formulation bienveillante), et la liste des sources citées dans cette section (sous-ensemble de `methodology_sources`). Le seuil +/- 15 est défini comme une constante documentée `PERCEPTION_THRESHOLD: i16 = 15` avec un doc-comment `///` citant `specs/00-foundations/SCORING.md` (lignes 70 à 72) pour AC #23.
- `report::charts` produit `String` SVG via `plotters` avec le `SVGBackend`. Deux fonctions : `radar_svg(&DimensionScores) -> String` et `benchmark_bars_svg(&[(Dimension, f32, BenchmarkPercentiles)]) -> String`.
- `report::typst_world` implémente le trait `typst::World` minimal pour fournir au compilateur Typst le source principal, les fichiers inclus (templates `.typ`), les polices, et les assets (logo, SVG des charts). Approche éprouvée pour utiliser Typst en bibliothèque (voir crate `typst-as-lib` 0.x pour inspiration).
- `report::pdf::build_pdf(report: &ReportData) -> AppResult<Vec<u8>>` assemble le `World`, compile, sérialise en PDF avec `typst_pdf::pdf`. Exposé comme `pub async fn` qui délègue le travail CPU dans `tokio::task::spawn_blocking` (compilation Typst est CPU-bound, ne doit pas bloquer l'executor).
- `report::strings` centralise les libellés FR (niveaux AI-CAM, effort `faible|moyen|élevé`, labels dimensions Cisco) et une fonction `sanitize(input: &str) -> String` qui remplace toute em dash résiduelle par un tiret simple et strip les emojis.
- `report::reference` expose le newtype `AuditReference(String)` et la fonction pure `audit_reference(audit_id: AuditId, finished_at: OffsetDateTime) -> AuditReference`. Aucun I/O, pas d'accès DB, déterministe. Détaillé plus bas dans la section "Numéro de référence d'audit".
- `report::token` produit un token aléatoire de 32 octets (256 bits, marge confortable au dessus du seuil 128 bits de l'AC #20) via `rand::rngs::OsRng`, encodé en base64url sans padding (longueur 43 caractères, sûr pour URL). Expose `generate() -> String`, `validate(&str) -> bool` (charset et longueur), et `expires_at(now) -> DateTime<Utc>` (now + 30 jours par défaut, configurable).
- `email::provider` définit le trait `EmailProvider` avec une seule méthode `async fn send(&self, msg: &OutgoingEmail) -> Result<(), EmailError>`. Deux impls : `ResendProvider` (HTTP API Resend via `reqwest` déjà présent) et `StubProvider` (en mémoire, utilisé en test et en mode dev sans clé API). Choix de provider via `AppConfig::email_provider`.
- `email::templates` rend les deux variantes (HTML + texte) du message via Askama, à partir d'une struct `ReportLinkContext { company_name, dashboard_url, expires_on }`. Aucun em dash, aucun emoji.
- `email::send_report_link(state, audit_id) -> AppResult<()>` orchestre : charge l'assessment, génère le token s'il n'existe pas encore et le persiste, compose le message, appelle le provider. Cette fonction est invoquée par le handler de fin d'audit en mode fire and forget (`tokio::spawn`), de sorte qu'une panne email ne bloque jamais la complétion de l'audit ni le téléchargement direct (AC #21).
- `routes::public_report::serve_pdf_by_token` charge l'audit par token, vérifie `report_token_expires_at > now`, refuse si audit non terminé, puis délègue à `report::render_pdf`. Pas d'auth, pas de cookie. 404 si token inconnu, page d'expiration si lien dépassé.

## Modèle de données

Le PDF lui même n'est pas archivé (régénération à la demande). Une migration unique est nécessaire pour porter le token de partage et son expiration.

### Choix de stockage du token

| Option | Avantages | Inconvénients |
|---|---|---|
| Colonnes `report_token` + `report_token_expires_at` sur `assessment` | Simple, une seule table à charger, jointure inutile | Couple le cycle de vie du lien à la ligne assessment, peu flexible si on veut un jour révoquer ou régénérer plusieurs liens |
| Table `report_links(audit_id, token, expires_at, revoked_at)` | Permet plusieurs liens actifs, révocation fine, audit trail | Sur-ingénierie pour la V1, un seul lien par audit suffit selon la spec |

Retenu : **trois colonnes sur `assessment`** (token, expiration, locale figée à l'envoi). Un seul lien par audit, généré à la fin du parcours, valable 30 jours, non révocable en V1. Si la V2 demande révocation ou multi-liens, on migrera vers une table dédiée sans rupture utilisateur (le token existant est conservé tel quel le temps de la migration).

### Migration SQL

Fichier `migrations/2026XXXXXX_add_report_token_to_assessment.sql` :

```sql
ALTER TABLE assessment ADD COLUMN report_token TEXT;
ALTER TABLE assessment ADD COLUMN report_token_expires_at DATETIME;
ALTER TABLE assessment ADD COLUMN report_token_locale TEXT
    CHECK (report_token_locale IN ('fr', 'en'));
CREATE UNIQUE INDEX idx_assessment_report_token ON assessment(report_token);
```

L'index unique sur `report_token` sert deux objectifs : look up O(log n) par token sur la route publique, et garantie d'unicité au niveau base au cas où la génération produirait une collision (probabilité négligeable sur 256 bits, mais l'index coûte zéro). La colonne `report_token_locale` est figée au moment de l'envoi de l'email (AC #33). Elle est `NULL` pour les audits historiques qui n'ont jamais reçu de lien tokenisé.

Note : aucune colonne `preferred_language` n'est ajoutée à `assessment`. La langue de l'audit en session est gérée côté serveur (cookie de session), pas en base. Justification dans la section "Internationalisation FR + EN".

### Structs Rust ajoutées

```rust
/// Données complètes prêtes à être rendues dans le PDF.
/// Construite à partir d'un Assessment terminé et de son Score calculé.
/// La locale est transportée pour que le pipeline de rendu sélectionne les
/// chaînes correspondantes du Catalog. Les valeurs numériques sont invariantes
/// entre FR et EN, conformément à AC #31.
pub struct ReportData {
    pub locale: Locale,
    pub generated_at: chrono::DateTime<chrono::Utc>,
    pub reference: AuditReference,
    pub company: CompanyHeader,
    pub score: ScoreSummary,
    pub dimensions: Vec<DimensionRow>,
    pub benchmark: BenchmarkSummary,
    pub perception: PerceptionSummary,
    pub strengths: [Highlight; 3],
    pub gaps: [Highlight; 3],
    pub action_plan: ActionPlan,
    pub methodology_sources: Vec<MethodologySource>,
    // Invariant AC #27 : aucun champ `email` dans ReportData.
    // L'adresse email du client n'est jamais transportée jusqu'au moteur de rendu.
    // Elle reste cantonnée au module `email::` et n'est lue qu'au moment de l'envoi.
}

/// Numéro de référence imprimé en couverture et en pied de page du PDF (AC #25).
/// Format `LUNA-YYYYMMDD-XXXXXX`. Newtype pour éviter de manipuler des `String` nues
/// dans `ReportData` et garantir au typage que la valeur a été construite par
/// `report::reference::audit_reference` (donc validée vis a vis du format).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReference(String);

impl AuditReference {
    /// Renvoie la forme textuelle complète, par exemple `LUNA-20260530-7K3M2A`.
    pub fn as_str(&self) -> &str { &self.0 }
}

impl std::fmt::Display for AuditReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub struct CompanyHeader {
    pub company_name: String,
    pub siren: String,
    pub naf_code: String,
    pub naf_label: String,
    pub size_bucket_label: String,
    pub audit_date: chrono::NaiveDate,
}

pub struct ScoreSummary {
    pub global: u8,                 // 0 à 100
    pub level_label: String,        // "Niveau 2 - Reproductible"
    pub level_description: String,  // phrase courte FR
}

pub struct DimensionRow {
    pub key: Dimension,             // enum existant
    pub label: &'static str,        // résolu via Catalog, "Stratégie" en FR, "Strategy" en EN
    pub score: u8,
    pub p50_sector: Option<u8>,
}

pub struct BenchmarkSummary {
    pub percentile: u8,             // 0 à 100
    pub sample_size: u32,
    pub naf_section: String,        // "J"
    pub size_bucket_label: String,  // "PME 50 à 249"
}

pub struct Highlight {
    pub label: String,        // résolu via Catalog selon la locale
    pub explanation: String,  // idem
}

/// Bloc "Gap de perception" rendu dans le PDF.
/// Voir specs/00-foundations/SCORING.md, ligne 67 (gap_perception = score_self - score_externes).
pub struct PerceptionSummary {
    pub score_self: u8,            // 0 a 100
    pub score_externes: u8,        // 0 a 100
    pub gap: i16,                  // peut etre negatif, plage utile -100 a +100
    pub zone: PerceptionZone,
}

/// Zone d'interpretation du gap, derivee cote Rust pour ne pas redupliquer le seuil dans le template Typst.
/// Seuils +/- 15 issus de SCORING.md (lignes 70 a 72).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerceptionZone {
    /// gap > +15, le declaratif depasse les signaux objectifs.
    Surevaluation,
    /// gap entre -15 et +15 inclus, cohérence raisonnable.
    Coherence,
    /// gap < -15, le declaratif est en retrait par rapport aux signaux objectifs.
    Sousevaluation,
}

pub struct ActionPlan {
    pub thirty_days: Vec<Action>,
    pub sixty_days: Vec<Action>,
    pub ninety_days: Vec<Action>,
}

pub struct Action {
    pub title: String,              // résolu selon la locale
    pub effort: Effort,             // enum invariant, libellé localisé au rendu
}

pub struct MethodologySource {
    pub label: &'static str,
    pub url: &'static str,
}
```

Invariant garanti par la construction : exactement 3 forces, 3 écarts, 2 à 4 actions par horizon. Si le scoring fournit moins, on complète par les recommandations sectorielles par défaut. Si plus, on tronque.

Le bloc `PerceptionSummary` est toujours présent dans `ReportData`. La zone est dérivée une seule fois par `report::perception::zone_from_gap` à la construction de `ReportData`, le template Typst ne fait que matcher sur la variante reçue. Cela évite de redupliquer la valeur +/- 15 dans deux endroits (Rust et Typst).

Structs additionnelles pour l'envoi email :

```rust
/// Message à émettre vers le provider email.
pub struct OutgoingEmail {
    pub to: String,
    pub from: String,           // "Lunatech AI Audit <audit@lunatech.com>"
    pub subject: String,        // "Votre rapport AI Readiness LUNA-YYYYMMDD-XXXXXX"
    pub html_body: String,
    pub text_body: String,
}

/// Contexte de rendu du template email.
#[derive(askama::Template)]
#[template(path = "email/report_link.html.askama")]
pub struct ReportLinkHtml<'a> {
    pub company_name: &'a str,
    pub dashboard_url: &'a str,
    pub expires_on: &'a str,    // "30 juin 2026"
    pub reference: &'a str,     // "LUNA-20260530-7K3M2A", repris du PDF (AC #26)
}

/// Lien tokenisé matérialisé.
pub struct ReportLink {
    pub token: String,                  // 43 caractères base64url
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub locale: Locale,                 // figée à l'envoi de l'email, persistée en base (AC #33)
}
```

Le bloc `ReportLinkContext` Askama est dupliqué par langue : `ReportLinkHtmlFr`, `ReportLinkHtmlEn`, `ReportLinkTextFr`, `ReportLinkTextEn`. Chaque struct pointe son template dans `templates/email/<locale>/`. Le `subject` est résolu directement en Rust depuis le `Catalog`, hors Askama.

## API surface

| Méthode | Path | Description |
|---|---|---|
| GET | `/audit/:id/report.pdf` | Téléchargement direct depuis la page de résultats. La langue est résolue via `LocaleExt` (session > Accept-Language > FR). Headers `Content-Type: application/pdf`, `Content-Disposition: attachment; filename="rapport-LUNA-...pdf"` (FR) ou `filename="report-LUNA-...pdf"` (EN). 409 Conflict si audit non terminé. 404 si id inconnu. |
| GET | `/rapport/:token` | Route publique servant le PDF à partir du token reçu par email. La langue est lue depuis `report_token_locale` en base, indépendamment de la session courante (AC #33). Mêmes headers, `Content-Disposition: inline`. 404 si token inconnu (page sobre, langue de la session ou défaut FR pour le rendu de la page d'erreur elle-même). 410 Gone + page localisée `expired.html` si lien expiré. 409 si audit pas encore terminé. |
| POST | `/preferences/locale` | Met à jour la locale en session. Champ formulaire `locale=fr|en` + champ caché `redirect_to`. Redirection 303 vers `redirect_to` après mise à jour. 400 si valeur invalide. Couvre AC #29. |

Le chemin `/rapport/:token` est court et lisible. Pas de `/r/:token` pour rester explicite côté utilisateur qui voit l'URL dans son client mail. Le token est embarqué dans l'URL sous forme base64url (charset `[A-Za-z0-9_-]{43}`), longueur fixe vérifiée avant accès DB pour éviter une requête sur entrée malformée.

Le `filename` est construit ainsi selon la locale (AC #32) :

- Locale FR : `rapport-LUNA-YYYYMMDD-XXXXXX.pdf`
- Locale EN : `report-LUNA-YYYYMMDD-XXXXXX.pdf`

Le préfixe et la portion `YYYYMMDD-XXXXXX` viennent du numéro de référence d'audit déjà calculé (cf. section "Numéro de référence d'audit"). Aucun caractère spécial, compatible Windows, macOS, Linux et email.

Fonctions Rust publiques exposées par `report` :

```rust
pub fn build_report_data(
    assessment: &Assessment,
    score: &Score,
    benchmark: &BenchmarkLookup,
    locale: Locale,
) -> AppResult<ReportData>;
pub async fn render_pdf(data: &ReportData) -> AppResult<Vec<u8>>;
pub fn generate_report_token() -> String;                     // 256 bits base64url
pub fn report_link_expiry(now: DateTime<Utc>) -> DateTime<Utc>; // now + 30 jours
pub fn report_filename(reference: &AuditReference, locale: Locale) -> String;
```

Fonctions publiques exposées par `email` :

```rust
/// Envoie le lien de rapport au client dans la langue passée en paramètre.
/// La locale est persistée dans `assessment.report_token_locale` (AC #33).
/// Idempotent : si un token actif existe, le réutilise sans changer la locale d'origine.
pub async fn send_report_link(state: &AppState, audit_id: AuditId, locale: Locale) -> AppResult<()>;
```

Fonctions publiques exposées par `i18n` :

```rust
pub enum Locale { Fr, En }
pub struct LocaleExt(pub Locale);     // extracteur Axum
pub struct Catalog { /* ... */ }      // accessible via Catalog::global()
pub fn resolve_from_accept_language(header: Option<&str>) -> Locale;
```

Aucune autre fonction n'est `pub` hors de ces modules.

## Dépendances nouvelles

| Crate | Version | Justification |
|---|---|---|
| `comemo` | 0.4 | Système de cache requis par `typst::World`. Présent indirectement via `typst` 0.11, on l'ajoute explicitement pour appeler `comemo::evict` après chaque rendu et éviter une fuite mémoire en service long. |
| `time` | 0.3 | Typst 0.11 demande un `time::OffsetDateTime` dans `World::today`. Plus léger que de reconvertir depuis chrono manuellement. |
| `ecow` | 0.2 | Typst expose des `EcoString` dans son API publique, on les manipule pour construire le source principal. Déjà transitivement présente, on la déclare. |
| `usvg` | 0.42 | Utilisée par `typst` pour parser les SVG embarqués. On la déclare pour pouvoir valider en pré-rendu nos SVG `plotters` et lever une erreur claire si malformés, sans planter le compilateur Typst. |
| `rand` | 0.8 | Génération du token de partage via `OsRng`. CSPRNG fourni par l'OS, qualité cryptographique requise par l'AC #20. |
| `base64` | 0.22 | Encodage du token en base64url sans padding. Crate ultra légère, déjà transitivement présente. |
| `blake3` | 1.5 | Hash déterministe utilisé par `report::reference` pour dériver les 6 caractères du numéro `LUNA-YYYYMMDD-XXXXXX`. Plus rapide que SHA-256 en pure Rust, sans dépendance système. |
| `toml` | 0.8 | Parsing des catalogues `locales/fr.toml` et `locales/en.toml` au démarrage. Déjà transitive via plusieurs crates, on la déclare. Alternative écartée : JSON, moins lisible pour des reviewers marketing. |
| `accept-language` | 3 | Parsing de l'entête HTTP `Accept-Language` (qualité, fallback). Léger, sans dépendance. Alternative écartée : parser maison, fragile sur les valeurs multi-langues avec `q=`. |
| `tower-sessions` | 0.12 | Session signée côté serveur, support du cookie `locale`. À confirmer si déjà présent. Alternative écartée : cookie en clair, moins sûr. |

Pas de nouveau crate email lourd. Voir la section "Envoi email et lien tokenisé" pour la décision provider et l'usage de `reqwest` (déjà dans `Cargo.toml`).

Pas de `fluent-rs` ni de `rust-i18n`. Justification dans la section "Internationalisation FR + EN".

Pas d'autre crate. Pas de `tempfile`, pas de `which`, pas de wkhtmltopdf, pas de `printpdf`, pas de `lettre`. Justifications des alternatives écartées dans la section dédiée plus bas.

## Flux principal

```
Utilisateur clique "Télécharger le rapport"
        │
        ▼
GET /audit/:id/report.pdf
        │
        ▼
routes::report::download_pdf
        │
        ├── Assessment::load(db, id)
        │        └── 404 si introuvable
        │
        ├── garde-fou : completed_at IS NOT NULL
        │        └── 409 + message FR si audit incomplet
        │
        ├── scoring::compute(&assessment)
        │
        ├── scoring::benchmark::lookup(naf_section, size_bucket)
        │        └── graceful : pas de benchmark = section masquée
        │
        ├── report::build_report_data(&assessment, &score, &benchmark)
        │        └── assemble forces/écarts/plan FR
        │
        ├── report::render_pdf(&data)
        │        │
        │        └── spawn_blocking :
        │              ├── charts::radar_svg
        │              ├── charts::benchmark_bars_svg
        │              ├── TypstWorld::new(report.typ + assets + fonts)
        │              ├── typst::compile -> Document
        │              └── typst_pdf::pdf -> Vec<u8>
        │
        └── Response 200
              Content-Type: application/pdf
              Content-Disposition: attachment; filename="..."
              Body: bytes
```

Le `spawn_blocking` est wrappé dans `tokio::time::timeout(Duration::from_secs(5))` pour respecter le SLA de la spec (AC #16). Si dépassement, on renvoie 504 et un message FR `Le rapport prend trop de temps à se générer, veuillez réessayer.` Le timeout 3 s sur les appels externes ne s'applique pas ici car Typst tourne en local, mais l'enveloppe globale 5 s reste plus stricte que la spec.

### Flux complémentaire : envoi email et accès tokenisé

```
Fin du parcours d'audit (POST /audit/:id/step/N final)
        │
        ├── persistance des réponses
        ├── calcul du score
        ├── mise à jour completed_at
        ├── génération du report_token + expiry
        │        └── UPDATE assessment SET report_token, report_token_expires_at
        │
        ├── tokio::spawn(email::send_report_link(state, audit_id))
        │        │   (fire and forget, l'erreur est tracée mais n'interrompt pas la réponse)
        │        │
        │        ├── render Askama HTML + texte
        │        ├── EmailProvider::send (timeout 3 s)
        │        ├── succès -> tracing::info!(audit_id, "email envoyé")
        │        └── échec  -> tracing::error!(audit_id, error = %e)
        │
        └── Response 200 + redirect vers /audit/:id/result
                (le bouton de téléchargement direct reste disponible, AC #21)

Plus tard, l'utilisateur clique sur le lien dans son mail
        │
        ▼
GET /rapport/:token
        │
        ├── validation charset/longueur (43 base64url) -> 404 si invalide
        ├── SELECT * FROM assessment WHERE report_token = ?
        │        └── 404 + page FR si introuvable
        │
        ├── vérif report_token_expires_at > now
        │        └── 410 + templates/public_report/expired.html si expiré
        │
        ├── vérif completed_at IS NOT NULL
        │        └── 409 si non terminé (cas marginal)
        │
        ├── scoring::compute + benchmark::lookup
        ├── report::build_report_data
        ├── report::render_pdf (même pipeline que la route authentifiée)
        │
        └── Response 200
              Content-Type: application/pdf
              Content-Disposition: inline; filename="..."
```

Le `Content-Disposition` est `inline` sur la route publique pour permettre l'affichage direct dans le navigateur sans téléchargement forcé. Sur la route authentifiée il reste `attachment` pour préserver le geste explicite "Télécharger le rapport".

## Erreurs

Nouvelles variantes ajoutées à `AppError` :

```rust
#[error("audit non terminé, complétez le questionnaire avant de télécharger")]
AuditIncomplete,

#[error("erreur de rendu PDF : {0}")]
PdfRender(String),

#[error("délai de génération PDF dépassé")]
PdfTimeout,

#[error("erreur d'envoi du message email : {0}")]
EmailSend(String),

#[error("lien de rapport inconnu")]
ReportTokenInvalid,

#[error("lien de rapport expiré")]
ReportTokenExpired,

#[error("locale invalide : {0}")]
LocaleInvalid(String),
```

Mapping HTTP :

- `AuditIncomplete` -> `409 Conflict` + message localisé utilisateur. Couvre AC #17.
- `PdfRender(_)` -> `500` avec log `tracing::error!` du détail Typst. Le client reçoit `Erreur interne, le rapport n'a pas pu être généré.` (ou variante EN selon `LocaleExt`).
- `PdfTimeout` -> `504 Gateway Timeout` + message localisé.
- `EmailSend(_)` -> jamais converti en réponse HTTP. Cette variante est uniquement tracée côté serveur (`tracing::error!`) depuis le `tokio::spawn` qui orchestre l'envoi. Le parcours utilisateur n'est pas interrompu (AC #21).
- `ReportTokenInvalid` -> `404 Not Found` + page `not_found.html` (langue de la session ou FR par défaut, pas de stack trace, pas de leak du nombre de tentatives).
- `ReportTokenExpired` -> `410 Gone` + page `expired.html` invitant à relancer un audit (AC #19). Langue lue depuis `report_token_locale` si le token est connu mais expiré, sinon langue de session.
- `LocaleInvalid(_)` -> `400 Bad Request` sur `POST /preferences/locale`. Sur les autres routes, jamais propagée (la résolution Axum tombe sur le défaut FR).

Les erreurs Typst (compile diagnostics) sont converties via `From<typst::diag::SourceDiagnostic>` et concaténées dans `PdfRender(String)`. Aucun `unwrap`. Tout `?` propagé.

## Numéro de référence d'audit

Cette section couvre les AC #25 et #26 (numéro de référence imprimé en couverture, pied de page et email) et AC #27 (exclusion de l'adresse email du PDF).

### Format

```
LUNA-YYYYMMDD-XXXXXX
```

- Préfixe fixe `LUNA` pour identifier visuellement un numéro Lunatech AI Audit dans un email de support ou une discussion commerciale.
- `YYYYMMDD` : date de finalisation de l'audit, calculée en **UTC** à partir de `assessment.completed_at`. Décision PO actée le 2026-05-30 : UTC en V1 pour le déterminisme. Une journée de décalage avec l'heure locale du client en limite de fuseau est acceptable, le numéro ne sert pas à dater à la minute.
- `XXXXXX` : 6 caractères dans un alphabet majuscule contrôlé, dérivés de manière déterministe de `audit_id`. Pas d'aléa : deux téléchargements ou deux régénérations du même audit produisent toujours le même numéro.

### Dérivation des 6 caractères

Algorithme retenu :

```
seed         = audit_id.to_string().as_bytes()      // UUID v4 stringifié, stable
hash         = blake3::hash(seed)                   // 256 bits
bits         = hash.as_bytes()[..4]                 // 32 bits, on en utilise 30
crockford30  = base32_crockford(bits, length = 6)   // alphabet sans I, L, O, U
XXXXXX       = crockford30.to_uppercase()
```

Choix de l'encodage :

| Alternative | Cardinalité 6 car. | Alphabet | Lisibilité humaine | Verdict |
|---|---|---|---|---|
| **Base32 Crockford** | 2^30 environ 1.07 milliard | `0123456789ABCDEFGHJKMNPQRSTVWXYZ` (sans I, L, O, U) | Excellente, conçue pour épeler par téléphone | **Retenu** |
| Base32 RFC 4648 | 2^30 | `A-Z2-7` | Bonne mais confusion `O` vs `0` et `I` vs `1` | Écarté |
| Base36 (`0-9A-Z`) | 36^6 environ 2.17 milliards | Inclut `0`, `O`, `1`, `I`, `L` | Faible, confusions classiques | Écarté |
| Base62 (`0-9A-Za-z`) | 62^6 environ 56 milliards | Mélange majuscules et minuscules | AC #25 demande des majuscules, exclu d'office | Écarté |

Crockford retenu pour la lisibilité au téléphone et par email, et pour aligner la cardinalité (1.07 milliard) sur un compromis raisonnable entre brièveté et risque de collision. Voir Douglas Crockford, "Base32 Encoding", https://www.crockford.com/base32.html.

Choix du hash :

- **BLAKE3** retenu. Crate `blake3` 1.x, sans dépendances système, plus rapide que SHA-256 et déjà recommandée pour les usages non cryptographiques sensibles à la performance. Le besoin n'est pas cryptographique (le numéro est public en couverture), il s'agit d'une simple fonction de dispersion déterministe.
- SHA-256 serait équivalent en sortie utile, on évite l'ajout d'une dépendance supplémentaire si BLAKE3 ne tire pas d'autre transitive lourde. À confirmer en revue Cargo.

Ajout au tableau des dépendances : `blake3` 1.5 (voir section Dépendances mise à jour ci-dessous).

### Probabilité de collision

Sur 1.07 milliard de valeurs possibles, l'anniversaire approche 50% autour de 38 600 audits. Pour les volumes V1 attendus (centaines à quelques milliers d'audits par an), la probabilité d'une collision reste inférieure à 0.005% par paire d'audits proches. Décision : on **tolère la collision théorique**, on ne stocke pas le numéro en base, on ne pose pas d'index unique. Si un client en signale une un jour (probabilité quasi nulle), on traitera au cas par cas. Documenté ici pour ne pas y revenir.

### Signature et contrat

```rust
/// Construit le numéro de référence d'audit LUNA-YYYYMMDD-XXXXXX.
///
/// Déterministe : deux appels avec les mêmes (audit_id, finished_at) renvoient
/// la même valeur. `finished_at` est interprété en UTC pour la portion date.
/// `XXXXXX` est dérivé de `audit_id` via BLAKE3 + base32 Crockford (sans I, L, O, U).
///
/// # Exemple
/// ```
/// use uuid::Uuid;
/// use time::macros::datetime;
/// let id = Uuid::parse_str("3f9b1c2d-4a5e-4f6b-9c8d-7e1f2a3b4c5d").unwrap();
/// let r = audit_reference(AuditId(id), datetime!(2026-05-30 14:00 UTC));
/// assert!(r.as_str().starts_with("LUNA-20260530-"));
/// ```
pub fn audit_reference(audit_id: AuditId, finished_at: OffsetDateTime) -> AuditReference;
```

Pas de variante d'erreur : la fonction est totale (un `AuditId` est toujours hashable, un `OffsetDateTime` toujours formatable). Aucun `unwrap` car la conversion BLAKE3 -> base32 est purement arithmétique.

### Migration SQLx

**Aucune migration nécessaire**. Le numéro de référence est entièrement dérivé de `audit_id` (UUID déjà stocké) et de `assessment.completed_at` (déjà stocké pour AC #17). Pas de nouvelle colonne, pas d'index. Conforme à la règle "fonction pure, pas d'I/O".

### Rendu dans le PDF

- **Couverture (`cover.typ`)** : affiché en sous-titre discret sous la raison sociale, taille intermédiaire, mention `Référence : LUNA-YYYYMMDD-XXXXXX`.
- **Pied de page (`report.typ`)** : le `page(footer: ...)` existant héberge déjà la mention Lunatech et la pagination (AC #11). On y ajoute la référence à gauche, la mention Lunatech au centre, la pagination à droite. Trois zones distinctes, pas de doublon, pas de superposition avec la pagination.
- La valeur transite via le `World` Typst dans `data.json` sous la clé `reference`. Le template Typst la lit comme une chaîne et ne fait aucune mise en forme supplémentaire.

### Rendu dans l'email

Le numéro est inclus à la fois dans le sujet et dans le corps, pour faciliter la recherche client comme le rapprochement support.

- **Sujet** : `Votre rapport AI Readiness LUNA-YYYYMMDD-XXXXXX`. Court, scannable en boîte mail.
- **Corps HTML et texte** : une ligne `Référence : LUNA-YYYYMMDD-XXXXXX` placée sous le bouton CTA, en typo monospace pour le HTML.

Le contexte Askama `ReportLinkContext` est étendu d'un champ `reference: String`.

### Exclusion de l'adresse email du PDF (AC #27)

Garantie en trois couches.

1. **Au niveau du type** : `ReportData` ne possède pas de champ `email` (ni `client_email`, ni équivalent). Le linter type-checker rejette toute tentative d'ajout sans modification de la spec. Commentaire en clair dans la définition (voir struct plus haut).
2. **Au niveau du constructeur** : `build_report_data(&assessment, &score, &benchmark)` ne lit jamais `assessment.client_email`. Test unitaire dédié sur la fonction de construction qui asserte que la sérialisation JSON de `ReportData` ne contient pas la chaîne email de la fixture.
3. **Au niveau des métadonnées Typst** : on configure explicitement le bloc `set document(...)` du template `report.typ` avec :
   - `title = "Audit AI Readiness " + reference`
   - `author = "Lunatech"`
   - `keywords = ("AI Readiness", "Lunatech", "Audit")`
   - Pas de `description`, pas de `subject` contenant la raison sociale ou autre PII susceptible de leak. La raison sociale apparaît dans le contenu visible mais reste hors `keywords` pour éviter une exposition automatique aux moteurs d'indexation PDF.
   Aucun champ ne reçoit la valeur de l'email client.

Test de non régression : un test integration rend le PDF pour une fixture dont l'email est `unique-canary-xyz@example.test`, puis recherche cette chaîne à la fois dans le `.typ` généré (snapshot `insta`) et dans le texte extrait du PDF (via `lopdf`). Le test échoue si la chaîne apparaît n'importe où.

### Mise à jour des dépendances

Ajout au tableau des Dépendances nouvelles :

| Crate | Version | Justification |
|---|---|---|
| `blake3` | 1.5 | Hash déterministe pour dériver les 6 caractères du numéro de référence. Rapide, sans dépendance C, alternative écartée SHA-256. |

## Page "Prochaines étapes avec Lunatech"

Cette section couvre l'AC #28. Le PDF inclut en V1 une demi-page sobre, statique, placée juste avant la section "Méthodologie et sources".

### Position dans la pagination

Ordre confirmé des sections rendues par `report.typ` :

```
cover.typ
score_global + radar
benchmark sectoriel
perception.typ
forces et écarts
plan_30_60_90.typ
cta.typ                <-- nouveau, demi-page
methodologie.typ
```

La page CTA arrive donc juste après le plan 30-60-90 et juste avant la méthodologie. Elle clôt la partie "action" sur une note d'ouverture concrète, tandis que la méthodologie reste en fin de document comme matériau de confiance, lisible à part.

### Structure du template `cta.typ`

Un seul fichier, aucun SVG, aucun visuel complexe. Squelette attendu :

```
#import "styles.typ": *

#section_title("Prochaines étapes avec Lunatech")

#para(
  "Cet audit donne une photographie de votre maturité AI à date. " +
  "Pour transformer ce diagnostic en mouvement, Lunatech propose trois modalités " +
  "d'accompagnement, calibrées selon l'ampleur de la dimension à renforcer."
)

#list_block((
  ("Atelier de cadrage", "une demi-journée offerte, pour transformer un écart prioritaire en projet pilote."),
  ("Prototypage rapide", "4 à 6 semaines, pour démontrer la valeur d'un cas d'usage sur un périmètre restreint."),
  ("Accompagnement long", "sur une dimension faible (data, talents, gouvernance), avec un binôme Lunatech."),
))

#contact_block(
  email: data.contact_email,
  reference: data.reference,
)

#legal_note(
  "L'audit Lunatech AI Audit est offert et sans engagement."
)
```

Le helper `contact_block` rend deux lignes :

1. une invitation `Pour échanger, écrivez à <data.contact_email>`,
2. une consigne `Merci d'indiquer le numéro de référence <data.reference> dans le sujet de votre mail.`

Le helper `legal_note` applique un style discret (gris, taille réduite) pour la mention "offert et sans engagement".

Aucun appel à `image(...)`, aucun graphique. Hauteur visée : demi-page A4 (environ 14 cm utiles, marges incluses). Si le contenu dépasse, on resserre l'interligne du `para` d'accroche plutôt que de laisser déborder sur la page suivante.

### Où vit la copie FR : template Typst, pas le module `strings`

Tranché : la copie FR (accroche, libellés des 3 modalités, mention légale) vit **directement dans `templates/report/cta.typ`**. Justification :

| Option | Avantages | Inconvénients | Verdict |
|---|---|---|---|
| Copie en dur dans `cta.typ` | Reviewable comme du contenu marketing, modifiable sans recompilation Rust, pas de plomberie de passage de valeurs | Couplage template / contenu, mais c'est exactement ce qu'on veut pour de la copie statique | **Retenu** |
| Copie dans `report::strings` | Centralisation des libellés, accessible aux tests Rust directs | Force à exposer chaque phrase comme constante Rust, multiplie les frontières, bruit dans `strings.rs` qui doit rester techinique (niveaux AI-CAM, efforts, sanitize) | Écarté |
| Copie dans un fichier `.md` ou `.txt` séparé | Lisibilité maximale pour marketing | Ajout d'un chargement runtime + chemin virtuel `World` supplémentaire pour zéro gain V1 | Écarté |

Conséquence : aucune nouvelle constante FR n'est ajoutée à `report::strings`. Le module reste dédié aux libellés techniques et à la sanitisation. Les tests de non régression sur la copie marketing (em dash, emoji, présence des 3 modalités, présence de "offert et sans engagement") attaquent directement le PDF rendu, pas un symbole Rust.

### Impact sur `ReportData`

**Aucun nouveau champ requis** pour la V1 statique. Confirmé explicitement pour éviter une dérive ultérieure.

La page CTA n'a besoin que de deux valeurs déjà présentes ou triviales à injecter :

- `data.reference` : déjà transporté par `ReportData.reference` (`AuditReference`) pour les AC #25 et #26.
- `data.contact_email` : nouvelle valeur, mais **pas dans `ReportData`**. Elle vit dans `AppConfig` (variable d'environnement, cf. section suivante) et est injectée dans le payload `data.json` du `World` Typst au moment du rendu, en sus de `ReportData` sérialisé. Cela évite de salir `ReportData` avec un champ qui ne dépend pas de l'audit.

Concrètement, `report::pdf::render_pdf` construit le JSON virtuel du `World` en mergeant `serde_json::to_value(&report_data)` avec `{"contact_email": cfg.lunatech_contact_email}`. Une seule clé ajoutée, ciblée, documentée.

Pas de personnalisation par score en V1. Reporté V2 sous condition d'avoir des données d'usage, comme acté dans la spec (section Hors scope).

### Variable d'environnement pour l'email de contact

Retenu : **variable d'environnement dédiée `LUNATECH_CONTACT_EMAIL`**, avec valeur par défaut documentée `ai-audit@lunatech.com`.

| Option | Avantages | Inconvénients | Verdict |
|---|---|---|---|
| Constante Rust en dur dans `cta.typ` ou `strings.rs` | Zéro configuration, valeur unique | Tout changement marketing exige un déploiement, et le test snapshot devient un point de friction à chaque rotation d'adresse | Écarté |
| Variable d'env `LUNATECH_CONTACT_EMAIL` avec défaut | Configurable par ops, testable par injection, défaut sain pour le dev | Une clé de config de plus, mais c'est négligeable | **Retenu** |
| Réutilisation de `EMAIL_REPLY_TO` | Économise une clé | Mélange deux usages distincts : `EMAIL_REPLY_TO` est l'adresse de réponse technique aux mails envoyés par Resend, `LUNATECH_CONTACT_EMAIL` est l'adresse marketing affichée dans le rapport. Pas la même responsabilité, pas le même propriétaire | Écarté |

Ajout au tableau des variables d'environnement :

| Clé | Requis | Exemple | Description |
|---|---|---|---|
| `LUNATECH_CONTACT_EMAIL` | non | `ai-audit@lunatech.com` | Adresse de contact affichée dans la page "Prochaines étapes avec Lunatech" du PDF. Défaut documenté `ai-audit@lunatech.com`. Adresse à confirmer côté ops avant la mise en prod, candidate alternative `contact@lunatech.com`. |

Validation au démarrage : si la variable est définie, on vérifie qu'elle ressemble à une adresse email (regex simple `^[^@\s]+@[^@\s]+\.[^@\s]+$`). Sinon on log un `warn!` et on retombe sur le défaut.

### Tests dédiés à la page CTA

- **Integration `render_pdf`, présence de la section CTA (AC #28)** : sur une fixture standard, l'extraction texte via `lopdf` du PDF rendu contient :
  - la chaîne `Prochaines étapes avec Lunatech`,
  - les trois libellés `Atelier de cadrage`, `Prototypage rapide`, `Accompagnement long`,
  - les durées `une demi-journée`, `4 à 6 semaines`,
  - l'adresse email injectée (par défaut `ai-audit@lunatech.com`),
  - la mention exacte `offert et sans engagement`,
  - la chaîne `numéro de référence` suivie de la valeur `LUNA-YYYYMMDD-XXXXXX` attendue.
- **Canary, absence d'em dash et d'emoji dans la section CTA** : on rend le PDF, on extrait le texte de la page contenant `Prochaines étapes avec Lunatech`, et on asserte qu'aucun codepoint parmi U+2014 (em dash), U+2013 (en dash), et la plage emoji (U+1F300 à U+1FAFF, U+2600 à U+27BF) n'apparaît dans cette page.
- **Canary, sobriété rédactionnelle** : sur la même page, on vérifie l'absence d'une petite liste blanche de superlatifs courants (`exceptionnel`, `incontournable`, `leader`, `unique au monde`, `révolutionnaire`). Liste volontairement restreinte pour ne pas devenir un frein à toute évolution éditoriale légitime, juge donnée au reviewer en revue.
- **Snapshot `cta.typ`** : un snapshot `insta` du fichier statique est figé pour détecter toute modification accidentelle de la copie marketing. La mise à jour du snapshot exige une revue explicite.
- **Configuration** : un test unitaire sur `AppConfig::from_env` couvre 1) absence de `LUNATECH_CONTACT_EMAIL` -> défaut `ai-audit@lunatech.com`, 2) valeur valide acceptée, 3) valeur invalide -> warn + fallback défaut.

Ces tests s'ajoutent à la matrice existante, sans toucher les tests de couverture des autres AC.

### Position dans la couverture des AC

Une nouvelle ligne est ajoutée à la table "Couverture des acceptance criteria" (cf. section dédiée) :

| AC | Couvert par |
|---|---|
| 28 | `templates/report/cta.typ` rendu entre `plan_30_60_90.typ` et `methodologie.typ`, copie FR statique dans le template, email de contact injecté via `LUNATECH_CONTACT_EMAIL` (défaut `ai-audit@lunatech.com`), numéro de référence repris depuis `ReportData.reference`, mention "offert et sans engagement" en bloc légal, tests integration + canary em dash / emoji / superlatifs |

## Envoi email et lien tokenisé

### Fournisseur email retenu

| Fournisseur | Intégration Rust | Faible volume | Observabilité | Verdict |
|---|---|---|---|---|
| **Resend** | API HTTP JSON simple, SDK officiel Rust léger, `reqwest` suffit | 3 000 mails gratuits par mois, palier au dessus à 20 dollars | Webhooks, dashboard, logs détaillés | **Retenu** |
| Postmark | API HTTP JSON équivalente | 100 mails gratuits, puis 15 dollars | Très bonne réputation transactionnelle, dashboards | Écarté (palier gratuit insuffisant pour le pic de démo) |
| AWS SES | SDK `aws-sdk-sesv2`, plus volumineux | Très bas coût, mais sandbox initial pénible | CloudWatch, complexe à brancher | Écarté (overhead opérationnel disproportionné pour la V1) |
| SMTP générique via `lettre` | Mature, async via `lettre-tokio` | Dépend du relais sous jacent | Aucune observabilité en propre | Écarté (pas de provider SMTP Lunatech prêt à l'emploi, et `lettre` ajoute une grosse surface) |

Choix : **Resend**. Argument décisif : intégration via simple `POST https://api.resend.com/emails` avec `reqwest` (déjà dans la stack), pas de nouveau crate, dashboard intégré pour suivre les bounces en démo client, palier gratuit confortable pour la V1.

Alternative écartée la plus proche : Postmark. Qualité de delivery équivalente, mais palier gratuit insuffisant pour une démo à plusieurs prospects.

### Crate utilisée

Aucun SDK Resend officiel n'est requis. On appelle l'API HTTP directement via `reqwest` (déjà dans `Cargo.toml`) avec un timeout 3 s (règle d'or projet). Le payload JSON tient en 6 champs. Cela évite d'ajouter un wrapper de 2 000 lignes pour 30 lignes utiles.

Le trait `EmailProvider` permet de switcher facilement vers Postmark ou SES sans toucher au site d'appel, et permet surtout d'injecter un `StubProvider` en test (voir section Tests).

### Templating

Askama est déjà dans la stack (templates Typst pour le rapport et HTMX pour le frontend). Deux templates par mail :

- `templates/email/report_link.html.askama` : version HTML, structure simple (1 paragraphe d'intro, 1 bouton CTA, 1 ligne `Référence : LUNA-YYYYMMDD-XXXXXX`, 1 paragraphe de signature Lunatech, mention expiration 30 jours). Inline CSS minimal pour compatibilité Outlook. Le sujet du message est `Votre rapport AI Readiness LUNA-YYYYMMDD-XXXXXX` (AC #26).
- `templates/email/report_link.txt.askama` : version texte brut pour les clients qui n'affichent pas HTML et pour améliorer la délivrabilité.

Les deux versions sont strictement sans em dash ni emoji. Une CI rule basique (un `grep` sur les codepoints U+2014 et U+2013) bloque toute régression future dans `templates/email/`.

### Génération du token

```text
OsRng -> 32 octets -> base64url sans padding -> 43 caractères
```

Choix de `rand::rngs::OsRng` plutôt qu'UUID v4 :

| Aspect | OsRng 256 bits | UUID v4 |
|---|---|---|
| Entropie | 256 bits | 122 bits |
| Marge sur seuil AC #20 (128 bits) | 128 bits de marge | -6 bits, accepté mais limite |
| Format URL | base64url 43 caractères | 36 caractères avec tirets |
| Devinable | non | non |
| Révèle SIREN ou id interne | non | non |

OsRng retenu pour la marge confortable et le format compact. Le token est strictement opaque, sans préfixe d'environnement ni de version, pour ne fuiter aucune information.

### Stockage

Voir section Modèle de données : deux colonnes sur `assessment`, index unique sur `report_token`.

### Déclenchement de l'envoi

L'envoi est déclenché à la **toute fin du parcours d'audit**, juste après la persistance du score et le marquage `completed_at`. Choix de stratégie :

| Stratégie | Latence ressentie | Robustesse | Verdict |
|---|---|---|---|
| Bloquant inline (await dans le handler final) | Ajoute 200 à 1 500 ms à la réponse finale, lié à Resend | Échec mail = échec parcours, sauf catch | Rejeté |
| `tokio::spawn` fire and forget | Zéro latence ajoutée | Échec mail = log + parcours OK, conforme AC #21 | **Retenu** |
| File de messages (sidekiq-like) | Zéro latence, retry géré | Surcouche disproportionnée pour la V1 | Rejeté V1 |

Retenu : `tokio::spawn` lancé depuis le handler de fin d'audit. La task capture un `Arc<AppState>` cloné, applique un timeout 3 s sur l'appel HTTP Resend, et trace en `error!` toute défaillance avec `audit_id` en field structuré.

**Pas de retry automatique en V1**. La doc Resend indique un SLA de delivery élevé, et le téléchargement direct reste toujours disponible. Si la décision produit V1.1 demande un retry, on ajoutera une stratégie exponentielle (1 retry à 30 secondes, 1 retry à 5 minutes) sans changer la signature publique.

### Variables d'environnement

Ajoutées à `AppConfig` (`src/config.rs`), chargées au démarrage. Au moins une est requise (`BASE_URL`), les autres ont un fallback dev.

| Clé | Requis | Exemple | Description |
|---|---|---|---|
| `BASE_URL` | oui | `https://audit.lunatech.com` | Préfixe pour construire le lien `BASE_URL/rapport/<token>`. Validé au démarrage (URL absolue, scheme https en prod). |
| `EMAIL_PROVIDER` | non | `resend` ou `stub` | Sélecteur. `stub` par défaut en dev et test. |
| `EMAIL_PROVIDER_API_KEY` | requis si `resend` | `re_xxxxxxxxxxxx` | Clé API Resend. Échec démarrage si provider Resend sans clé. |
| `EMAIL_FROM` | oui | `Lunatech AI Audit <audit@lunatech.com>` | Adresse expéditeur, doit correspondre à un domaine vérifié côté Resend. |
| `EMAIL_REPLY_TO` | non | `contact@lunatech.com` | Adresse de réponse, fallback sur `EMAIL_FROM`. |
| `LUNATECH_CONTACT_EMAIL` | non | `ai-audit@lunatech.com` | Adresse de contact affichée dans la page "Prochaines étapes avec Lunatech" du PDF (AC #28). Défaut `ai-audit@lunatech.com`. Indépendante de `EMAIL_REPLY_TO` car portée par marketing, pas par ops mail. |

Pas de `EMAIL_TIMEOUT_MS` : le timeout 3 s est fixé en dur (règle d'or projet).

- **Unit `report::data`** : construction `ReportData` depuis un `Assessment` fixture. Vérifier troncature à 3 forces/écarts, complétion si moins, ordre par sévérité. Vérifier `sanitize()` retire em dash et emoji. Vérifier que `PerceptionSummary` est correctement renseigné (gap = score_self - score_externes, zone cohérente).
- **Unit `report::perception::zone_from_gap`** : table de cas couvrant les trois zones et leurs bornes : gap = +16 -> Surevaluation, gap = +15 -> Coherence, gap = 0 -> Coherence, gap = -15 -> Coherence, gap = -16 -> Sousevaluation, plus deux cas extrêmes (+100 et -100). Couvre AC #22 et #23.
- **Unit `report::perception` libellés** : vérifier que le paragraphe pédagogique de chaque zone est non vide, sans em dash, sans emoji, contient le mot "calcul" et les bornes "+15" et "-15", et que la formulation de la zone Surevaluation est neutre et non culpabilisante (absence de termes comme "erreur", "faux", "biais"). Vérifier que la liste des sources citées contient au moins deux entrées parmi `Sopra Steria 2025`, `METR RCT 2025`, `arXiv 2502.15870`. Couvre AC #23 et #24.
- **Unit `report::charts`** : appeler `radar_svg` avec des `DimensionScores` connus, vérifier que le SVG produit est non vide, parseable par `usvg`, contient les 6 labels FR exacts (`Stratégie`, `Données`, `Infrastructure`, `Talents`, `Gouvernance`, `Culture`). Couvre AC #4.
- **Unit `report::strings`** : table de cas pour `sanitize` (em dash U+2014, en dash U+2013, emojis variés). Couvre AC #12.
- **Unit slug filename** : table de cas (accents, espaces, apostrophes) pour la fonction de nommage.
- **Integration `render_pdf`** : génère un PDF complet depuis une fixture, vérifie :
  - signature magique `%PDF-1.` en tête,
  - taille raisonnable (10 à 200 Ko),
  - parseable par `lopdf` (ajout en `dev-dependencies` uniquement, pas en runtime),
  - extraction texte contient `Lunatech`, `Niveau`, `30 jours`, `60 jours`, `90 jours`, raison sociale fixture,
  - extraction texte contient `Gap de perception`, la valeur numérique du gap, et le libellé de la zone (par exemple `cohérence`). Trois fixtures sont rendues (une par zone) et chaque PDF est vérifié pour le libellé attendu et la mention d'au moins deux sources parmi `Sopra Steria`, `METR`, `arXiv 2502.15870`.
  Couvre AC #3, #5, #9, #11, #22, #23, #24.
- **Integration handler** : `axum::Router` de test, GET sur audit terminé renvoie 200 + headers attendus. GET sur audit incomplet renvoie 409 + corps FR. Couvre AC #1, #2, #17.
- **Idempotence (AC #15)** : appeler `render_pdf` deux fois sur les mêmes données, comparer hash SHA-256 du résultat. Typst peut introduire un `CreationDate` non déterministe ; on force `world.today()` à une date fixée dans le test pour stabiliser.
- **Snapshot `.typ`** : `insta` snapshot du source Typst généré (avant compilation) à partir d'une fixture. Permet de relire les diffs en review sans installer Typst CLI. Ajout `insta` 1.x en `dev-dependencies`.
- **CI sans Typst** : tous les tests utilisent la crate `typst` 0.11 en bibliothèque, aucune dépendance à un binaire externe. La CI Linux et macOS exécute la suite complète. Pas besoin d'installer un PDF reader pour les tests, on s'arrête à la validation binaire.
- **Manuel** : `cargo run`, parcours complet, ouverture du PDF dans Aperçu, Chrome, Adobe Reader. Check-list dans la PR. Couvre AC #14.
- **Unit `report::token`** : 1) la sortie a la longueur attendue et le charset base64url, 2) 10 000 appels successifs sont uniques, 3) `expires_at(now)` retourne `now + 30 jours` exact (couvre AC #19 et #20).
- **Unit `email::templates`** : rendu HTML et texte sur un contexte fixture, vérification de l'absence d'em dash et d'emoji, présence du lien complet avec token, mention "30 jours" ou date d'expiration formatée FR.
- **Integration `email::send_report_link` avec StubProvider** : on injecte `StubProvider` dans `AppState`, on déclenche `send_report_link`, on vérifie que le stub a reçu exactement 1 message, avec destinataire, expéditeur, sujet et lien attendus. Couvre AC #18.
- **Integration handler public** : 1) GET `/rapport/<token-valide>` retourne 200 PDF, 2) GET `/rapport/<token-inconnu>` retourne 404 + corps FR sans leak, 3) GET `/rapport/<token-expiré>` retourne 410 + page expirée FR, 4) GET `/rapport/<token-malformé>` retourne 404 sans toucher la DB. Couvre AC #19 et #20.
- **Integration graceful degradation** : on configure un `FailingProvider` qui renvoie systématiquement `EmailError`. On déclenche la fin d'audit. Assertions : la réponse HTTP du parcours utilisateur est OK, le téléchargement direct fonctionne, et un log `error!` a bien été émis (capture via `tracing-test`). Couvre AC #21.
- **Test SQL** : la migration tourne sur une DB neuve et sur une DB déjà peuplée d'audits existants. Les colonnes `report_token` acceptent NULL pour les audits historiques.
- **Unit `report::reference` déterminisme (AC #25)** : pour un même couple `(audit_id, finished_at)`, 100 appels successifs renvoient strictement la même chaîne. Deux `audit_id` différents avec le même `finished_at` produisent deux chaînes différentes (cas testé sur 10 paires aléatoires).
- **Unit `report::reference` format (AC #25)** : la sortie est validée contre la regex `^LUNA-\d{8}-[A-Z0-9]{6}$` sur un échantillon de 1 000 entrées tirées au hasard.
- **Unit `report::reference` alphabet Crockford (AC #25)** : aucun caractère parmi `I`, `L`, `O`, `U` n'apparaît dans la portion `XXXXXX` sur 10 000 tirages. Test exhaustif sur l'alphabet attendu `0123456789ABCDEFGHJKMNPQRSTVWXYZ`.
- **Unit `report::reference` portion date (AC #25)** : la portion `YYYYMMDD` correspond bien à la date UTC de `finished_at`. Cas limite : `finished_at = 2026-05-30 23:30 Europe/Paris` (soit `2026-05-30 21:30 UTC`) donne `20260530`. Cas inverse : `finished_at = 2026-05-31 01:30 Europe/Paris` (soit `2026-05-30 23:30 UTC`) donne `20260530`. Documente le comportement UTC choisi.
- **Snapshot couverture et pied de page (AC #25)** : le snapshot `insta` du source Typst généré contient la chaîne `LUNA-` deux fois (une en couverture, une en pied de page). Recherche regex pour ne pas dépendre du wrapping ligne.
- **Integration PDF rendu, présence du numéro (AC #25)** : extraction texte via `lopdf` sur le PDF rendu, le numéro complet `LUNA-YYYYMMDD-XXXXXX` apparaît au moins deux fois.
- **Unit email sujet et corps (AC #26)** : le rendu Askama du sujet contient exactement la chaîne `LUNA-YYYYMMDD-XXXXXX` calculée pour la fixture. Le rendu du corps HTML et du corps texte contient également cette chaîne. Test croisé avec un autre `audit_id` pour vérifier la variation.
- **Integration absence email dans le PDF (AC #27)** : une fixture utilise l'email canary `unique-canary-xyz@example.test`. Le test rend le PDF, extrait le texte via `lopdf`, lit les métadonnées via `lopdf` (`/Title`, `/Author`, `/Subject`, `/Keywords`), et asserte que la chaîne canary n'apparaît dans **aucun** de ces emplacements. Le snapshot `insta` du `.typ` généré est également scanné pour la même chaîne.
- **Property-based absence email (AC #27)** : test `proptest` qui tire 50 emails fictifs au format `<random>@<random>.test`, alimente l'`Assessment` fixture, construit le `ReportData`, sérialise en JSON, et vérifie que la chaîne email n'apparaît jamais dans la sortie. Couvre toute future régression du constructeur.

### Tests dédiés à l'internationalisation FR + EN

- **Unit `i18n::Catalog` parité des clés** : à `cargo test`, charger `fr.toml` et `en.toml`, comparer l'ensemble des chemins de clés (récursivement). Toute clé présente d'un côté et pas de l'autre fait échouer le test avec un message clair listant les manquantes. Couvre AC #31.
- **Unit `Locale::from_str`** : table de cas (`"fr"`, `"FR"`, `"fr-FR"`, `"en-US"`, `"de"`) avec acceptations et rejets attendus. Le rejet renvoie `AppError::LocaleInvalid`.
- **Unit `resolve_from_accept_language`** : table de cas couvrant `Accept-Language: fr-FR,fr;q=0.9,en;q=0.8`, `en-US,en;q=0.9,fr;q=0.5`, `de,nl;q=0.8`, valeur vide, absente. Vérifie le tri par qualité et le fallback FR.
- **Integration extracteur `LocaleExt`** : `axum::Router` de test, requête avec session contenant `locale=en` -> EN. Requête sans session mais avec `Accept-Language: en` -> EN. Requête sans session sans header -> FR. Requête avec session `locale=fr` et `Accept-Language: en` -> FR (la session prime). Couvre AC #30.
- **Integration `POST /preferences/locale`** : POST `locale=en` + `redirect_to=/audit/abc/result`, vérifie 303 vers `redirect_to`, vérifie que la session a été mise à jour. POST `locale=de` -> 400. POST sans `redirect_to` -> redirection vers `/`. Couvre AC #29.
- **Snapshot PDF FR vs EN, même fixture** : rendu de la même fixture audit en FR puis en EN. Trois assertions :
  1. Snapshot `insta` du source Typst FR et EN, lus en review pour valider la copie.
  2. Nombre de pages identique à 1 près (comptage via `lopdf`).
  3. Toutes les valeurs numériques (score, percentile, gap, taille échantillon) identiques entre les deux versions, extraites du texte PDF. Couvre AC #31.
- **Canary, mots-déclencheurs FR dans le PDF EN** : liste fixe `["Stratégie", "Données", "Méthodologie", "Référence", "Niveau", "Optimisé", "Reproductible", "Défini", "écart", "faible", "moyen", "élevé"]`. Extraction texte via `lopdf` du PDF EN, assertion d'absence de chaque mot. La présence d'un seul mot fait échouer le test.
- **Canary, mots-déclencheurs EN dans le PDF FR** : liste fixe `["Strategy", "Data", "Methodology", "Reference", "Level", "Optimized", "Reproducible", "Defined", "gap", "low", "medium", "high"]`. Mêmes assertions inversées. Couvre AC #13 et AC #31.
  Note technique : la liste est ajustable, certains mots ambigus (`Score`, `Lunatech`, `Cisco`) sont exclus car identiques dans les deux langues.
- **Canary em dash et emoji, dans les deux langues** : extension du test existant à la version EN. Les codepoints U+2014, U+2013 et la plage emoji sont interdits aussi bien dans le rendu FR que dans le rendu EN. Vérifie particulièrement les libellés EN où le tiret cadratin est plus tentant éditorialement.
- **Integration nom de fichier (AC #32)** : GET `/audit/:id/report.pdf` avec session FR -> `Content-Disposition` contient `filename="rapport-LUNA-...pdf"`. Même requête avec session EN -> `filename="report-LUNA-...pdf"`.
- **Integration PDF tokenisé verrouille la locale (AC #33)** : 1) on crée un token avec `report_token_locale = 'en'`, 2) on appelle `GET /rapport/<token>` avec session FR -> le PDF rendu contient les libellés EN (`Strategy`, `Data`, etc.). 3) On change la locale en session via `POST /preferences/locale`, on rappelle `/rapport/<token>` -> toujours EN. 4) Le téléchargement direct `GET /audit/:id/report.pdf` rend FR (la session prime sur la route authentifiée). Couvre AC #33.
- **Integration email envoyé dans la bonne langue** : on déclenche `send_report_link(state, audit_id, Locale::En)` avec `StubProvider`. Le message capturé a un sujet en anglais (`Your AI Readiness report ...`), un corps issu de `templates/email/en/`, et la valeur `'en'` a été persistée dans `report_token_locale`. Test miroir pour FR.
- **Unit `report::filename`** : table de cas (`Locale::Fr`, `Locale::En`) sur une référence fixée, assertions sur les chaînes exactes attendues.
- **Snapshot templates email** : `insta` sur le rendu HTML et texte des 4 templates email (FR HTML, FR text, EN HTML, EN text) sur un même contexte fixture. Permet la revue marketing en diff.
- **Canary em dash dans `locales/`** : un test relit `fr.toml` et `en.toml` au format brut, scanne le contenu pour les codepoints U+2014 et U+2013, échec si trouvé. Hook ceinture et bretelles pour éviter une régression éditoriale dans les TOML.

Pas d'envoi email réel en test. Aucun secret Resend n'est manipulé par la CI.

## Décisions techniques motivées

### 1. Moteur de rendu Typst

Retenu : crate `typst` 0.11 en bibliothèque + `typst-pdf` 0.11 (déjà dans `Cargo.toml`). Pas de sous-process, pas de binaire externe. Avantages : zéro dépendance système, packaging trivial, contrôle total sur les polices et assets via le trait `World`. Inconvénient : on s'aligne sur la version 0.11 figée par notre Cargo, les mises à jour de Typst restent à notre charge.

Alternatives écartées :
- `tokio::process::Command` sur un binaire `typst` système. Rejet : oblige à installer Typst sur la machine cible, rend la CI plus lourde, sérialisation entrée par fichier temporaire, pas plus rapide.
- `printpdf` ou `genpdf` natifs Rust. Rejet : rendu typographique sensiblement inférieur, pas de gestion native des SVG embarqués, mise en page laborieuse pour un radar plus tableaux plus pied de page.
- `wkhtmltopdf` via HTML. Rejet : projet en fin de vie, qualité d'export variable, dépendance système lourde.

### 2. Génération du radar 6 dimensions

Retenu : SVG `plotters` côté Rust, embarqué dans Typst via `image("...svg")`. Avantages : un seul outil (`plotters` déjà déclaré), tests unitaires Rust faciles, déterminisme garanti (même seed = même SVG). Le SVG est inséré comme bytes en mémoire via le `World` (pas de fichier temp).

Alternative écartée : utiliser le package `cetz` ou `plot` côté Typst pur. Rejet : nécessite de packager les packages Typst en mode offline ou de configurer un cache de package, complexité supplémentaire pour zéro gain visuel.

### 3. Structure du module Rust

Arbre détaillé dans la section Architecture. Choix d'éclater `data.rs`, `charts.rs`, `pdf.rs`, `typst_world.rs`, `plan.rs`, `strings.rs` pour garder chaque fichier sous 200 lignes et testable isolément. Pas de trait abstrait `PdfRenderer`. Si on switche un jour de moteur, on refactor en bloc.

### 4. Modèle d'entrée

`ReportData` est une struct figée, construite en une passe par `build_report_data`. Pas de builder, pas de `Option<T>` cachant des erreurs silencieuses. Les champs vraiment optionnels (`benchmark` indisponible pour la section NAF) sont modélisés comme `Option<BenchmarkSummary>` au niveau de `ReportData`, et le template Typst masque la section correspondante. Graceful degradation conforme à la règle d'or.

### 5. Handler HTTP

Route déjà déclarée. Modifications :
- Devient `async fn` qui appelle `render_pdf` async.
- Ajoute le garde-fou `assessment.completed_at.is_some()` avant tout calcul. Si absent, renvoie `AppError::AuditIncomplete`.
- Compose le `Content-Disposition` avec un filename slugifié contenant la date `YYYY-MM-DD` (AC #2).
- Pas de cache disque. V1 régénère systématiquement (spec hors scope archivage). Le coût Typst pour ce template tourne autour de 200 à 500 ms en release, largement sous le SLA 5 s.

### 6. Templating Typst

Données passées au compilateur via le `World` :
- Source principal généré dynamiquement en Rust à partir du template versionné `templates/report/report.typ`, avec injection des valeurs via une approche `#let data = json("/data.json")`. Le fichier `/data.json` est servi virtuellement par le `World` à partir de `serde_json::to_vec(&report_data)`.
- Avantages : le template `.typ` reste un fichier statique relisible et reviewable, le code Rust ne génère pas de Typst à la main. Pas de CLI `--input`, pas de fichier temp disque.
- Les SVG (radar, barres) sont également servis par le `World` à des chemins virtuels `/radar.svg` et `/benchmark.svg`.

### 7. Polices et assets

- Polices Inter (Regular, Medium, SemiBold, Bold) embarquées dans `static/report/fonts/` et chargées en mémoire au démarrage de l'app via `include_bytes!`. Couvre AC #14 (pas de police manquante chez le lecteur, Typst incorpore les polices dans le PDF).
- Logo Lunatech SVG embarqué dans `static/report/lunatech-logo.svg`, lu via `include_bytes!`.
- Le `TypstWorld` expose ces ressources à des chemins virtuels (`/fonts/Inter-Regular.ttf`, `/lunatech-logo.svg`).
- Choix d'Inter : licence OFL, lisible à l'écran et à l'impression, neutre pour un document corporate, déjà répandu dans l'écosystème Lunatech. Pas de polices système.

### 8. Erreurs

Détaillé dans la section Erreurs. Pas de nouveau type top-level, on étend `AppError`.

### 9. Performance

- Cible spec : 5 secondes de bout en bout (AC #16).
- Compilation Typst d'un document de 4 à 6 pages : 200 à 500 ms en release sur un MacBook M1, jusqu'à 1 s sur un petit VPS.
- Génération SVG `plotters` : sous 50 ms par chart.
- I/O DB : sous 20 ms.
- Stratégie :
  - `spawn_blocking` pour la compilation Typst (CPU-bound).
  - Polices et logo chargés une seule fois dans `AppState` (cf. `OnceLock<FontBook>` ou `Arc<TypstAssets>`), évite de relire les fichiers à chaque requête.
  - `comemo::evict(20)` après chaque rendu pour purger le cache Typst et éviter une fuite mémoire en service long.
- Pas de cache de PDF en V1. Le coût de régénération est inférieur au coût de stockage et d'invalidation.

### 10. Tests

Voir la section dédiée. Point clé pour la CI : aucun binaire externe requis, tout en `cargo test`. Idempotence couverte par fixation du `today()` dans le `World` de test.

## Couverture des acceptance criteria

| AC | Couvert par |
|---|---|
| 1 | Route GET existante, bouton dans `templates/results.html` |
| 2 | Handler ajoute `Content-Type` et `Content-Disposition` avec nom de fichier localisé construit depuis `report::filename(reference, locale)` |
| 3 | Page de garde `cover.typ` + `CompanyHeader` dans `ReportData`, libellés via `data.strings` |
| 4 | `charts::radar_svg` avec 6 labels résolus depuis `Catalog::get(locale).report.dimensions`, embarqué dans Typst |
| 5 | `ScoreSummary.global` et niveau AI-CAM rendus en gros sur la page de garde, libellé du niveau résolu via `Catalog` |
| 6 | `BenchmarkSummary` + section dédiée dans `report.typ`, titre via `data.strings.report.section_benchmark` |
| 7 | `strengths: [Highlight; 3]` triée, libellés et explications résolus selon la locale |
| 8 | `gaps: [Highlight; 3]` triée, libellés et explications résolus selon la locale |
| 9 | `ActionPlan` avec 3 horizons et `Effort` enum, libellés (`faible/moyen/élevé` ou `low/medium/high`) via `Catalog` |
| 10 | `methodology_sources` rendu en bas du document, titre via `data.strings.report.section_methodology` |
| 11 | `report.typ` définit un `page(footer: ...)` avec mention, page courante, total ; libellé `Page` via `data.strings` |
| 12 | `strings::sanitize` + tests, pas d'em dash dans les templates, les TOML, ni les libellés, dans les deux langues |
| 13 | Tout le contenu rendu dans la langue résolue, libellés via `Catalog`, tests canary interdisent les mots de l'autre langue |
| 14 | Polices embarquées via Typst, test manuel sur 3 lecteurs |
| 15 | `today()` fixé via injection (chrono::Utc::now en prod, mockable en test), hash stable |
| 16 | `tokio::time::timeout(5s)` + perf attendue 0.5 à 1 s |
| 17 | Garde-fou `completed_at` + variante `AuditIncomplete`, message localisé |
| 18 | `email::send_report_link(state, audit_id, locale)` déclenché à la fin du parcours, expéditeur `EMAIL_FROM` marqué Lunatech, sujet et signature résolus depuis `Catalog` et templates Askama `templates/email/<locale>/` |
| 19 | `report_token_expires_at = now + 30 jours`, route publique sert `expired.html` localisé au delà |
| 20 | Token 256 bits via `OsRng`, base64url 43 caractères, opaque (pas de SIREN, pas d'id interne) |
| 21 | `tokio::spawn` fire and forget + log `error!` sur échec, téléchargement direct toujours disponible |
| 22 | `PerceptionSummary` dans `ReportData`, section `perception.typ` placée après la comparaison sectorielle, avant les forces et écarts, affichant `gap_perception` avec son signe |
| 23 | Paragraphe pédagogique FR servi par `report::perception` (intro, méthode de calcul, interprétation par zone Surevaluation / Coherence / Sousevaluation), zone dérivée côté Rust avec seuils +/- 15 issus de `SCORING.md` |
| 24 | `report::perception` expose la liste des sources citées dans la section (au moins deux parmi Sopra Steria 2025, METR RCT 2025, arXiv 2502.15870), formulation neutre validée par test unitaire |
| 25 | `report::reference::audit_reference` (BLAKE3 + base32 Crockford, 6 caractères), newtype `AuditReference` injecté dans `ReportData.reference`, rendu en couverture (`cover.typ`) et dans le pied de page (`report.typ`), date UTC de `completed_at`. Pas de migration. |
| 26 | Sujet email `Votre rapport AI Readiness LUNA-YYYYMMDD-XXXXXX` + ligne `Référence` dans le corps HTML et texte. Champ `reference` ajouté à `ReportLinkHtml` et `ReportLinkText`. |
| 27 | `ReportData` sans champ email, `build_report_data` ne lit jamais `assessment.client_email`, métadonnées Typst (`title`, `author`, `keywords`) contrôlées explicitement sans PII email, test snapshot + property-based de non régression |
| 28 | `templates/report/cta.typ` inséré entre `plan_30_60_90.typ` et `methodologie.typ`, copie résolue via `data.strings.cta.*` (sections `[cta]` dans `fr.toml` et `en.toml`), 3 modalités (atelier de cadrage offert / scoping workshop, prototypage rapide 4 à 6 semaines / rapid prototyping, accompagnement long / long-term support), bloc contact avec `LUNATECH_CONTACT_EMAIL` (défaut `ai-audit@lunatech.com`) + référence reprise depuis `ReportData.reference`, mention `offert et sans engagement` / `free and no commitment`, tests integration + canary em dash / emoji / superlatifs dans les deux langues |
| 29 | Sélecteur HTMX sur la page de résultats, `POST /preferences/locale` met à jour la session, application immédiate via redirection 303, locale figée à l'envoi de l'email côté serveur |
| 30 | Extracteur `LocaleExt` Axum implémente l'ordre `session > Accept-Language > Locale::Fr`, parsing via crate `accept-language` |
| 31 | Squelette unique de templates Typst, libellés résolus via `Catalog`, invariant de parité des clés FR/EN vérifié à `cargo test`, tests snapshot et numériques sur les deux rendus pour la même fixture |
| 32 | `report::filename(reference, Locale::Fr)` -> `rapport-LUNA-...pdf`, `report::filename(reference, Locale::En)` -> `report-LUNA-...pdf`, handler positionne `Content-Disposition` en conséquence |
| 33 | Colonne `report_token_locale` ajoutée à `assessment` dans la migration SQLx, valeur figée au moment de l'envoi de l'email, route `GET /rapport/:token` lit cette colonne et ignore la session, tests d'intégration dédiés FR et EN |

## Migration et compatibilité

Une migration SQL ajoute trois colonnes `report_token`, `report_token_expires_at` et `report_token_locale` à `assessment`, plus un index unique sur le token. Cf. section Modèle de données.

Le code existant `routes::report::download_pdf` est réécrit mais conserve sa signature publique (handler async Axum). Il prend désormais l'extracteur `LocaleExt`. La struct `ResultsTemplate` est étendue pour porter la locale courante et les libellés du sélecteur de langue. Le scoring engine n'est pas modifié, on consomme ses sorties.

Le handler de fin de parcours d'audit (probablement dans `routes/questionnaire.rs` ou équivalent, dernière étape) est étendu pour appeler `report::token::generate()`, persister token + expiration + locale courante (résolue via `LocaleExt`), puis `tokio::spawn(email::send_report_link(state, audit_id, locale))`. Aucune autre modification fonctionnelle.

Impact `Cargo.toml` : ajout de 9 crates (cf. tableau dépendances, dont `rand` et `base64` pour le token, `blake3` pour le numéro de référence, `toml`, `accept-language` et `tower-sessions` pour l'i18n). Aucune suppression. Pas de `lettre` ni de SDK email. Pas de `fluent-rs` ni de `rust-i18n`.

Aucune migration SQL supplémentaire n'est introduite par le numéro de référence : la fonction `audit_reference` est pure et dérive son résultat de `audit_id` et `completed_at`, tous deux déjà persistés (AC #25, AC #27 confirmés).

Impact configuration : 5 nouvelles clés d'environnement (cf. tableau Variables d'environnement). `BASE_URL` et `EMAIL_FROM` requises au démarrage, échec rapide avec message clair sinon.

Impact `CLAUDE.md` : la règle "tout en français" est remplacée par "bilingue FR + EN". Une tâche dédiée dans `/tasks` met à jour `CLAUDE.md` pour acter le périmètre bilingue.

## Zones à risque

- **Typst en runtime** : on dépend de la crate `typst` 0.11 figée. Si une CVE émerge ou si un upgrade vers 0.12 est requis, c'est un chantier dédié (API du trait `World` évolue entre versions). Mitigation : pin strict de la version dans `Cargo.lock`, surveillance via `cargo audit`.
- **Polices embarquées** : Inter pèse environ 1 Mo au total. Acceptable pour le binaire Rust. À surveiller si on ajoute d'autres familles plus tard.
- **Performance sur petit VPS** : la compilation Typst peut grimper à 1.5 s sur 1 vCPU bas de gamme. Le SLA 5 s reste tenable, mais en cas de charge concurrente on peut saturer. Mitigation V1.5 : limiter le nombre de compilations Typst simultanées via un `Semaphore` (capacité égale au nombre de vCPU).
- **Taille du PDF** : entre 80 et 200 Ko attendus (SVG vectoriels + polices subset). Aucun risque utilisateur. À tester sur un cas extrême (texte FR long dans une recommandation).
- **Déterminisme** : Typst injecte par défaut une date de création dans les métadonnées PDF. On force `today` côté `World` pour stabiliser les tests. En prod le PDF du jour J peut différer du PDF du jour J+1 sur ce seul champ, ce qui reste acceptable au regard de l'AC #15 (idempotence dans un même audit, pas sur la durée).
- **Sanitisation em dash** : si un libellé issu de la base contient un em dash (saisie utilisateur future), il faut le strip avant rendu. Couvert par `strings::sanitize` appelé sur chaque champ texte de `ReportData` avant rendu, y compris les champs venant de la DB.
- **Délivrabilité email** : un domaine expéditeur Lunatech doit être vérifié côté Resend (SPF, DKIM, DMARC) avant le passage en prod. Pré-requis ops à porter en ticket à part. En attendant, sandbox Resend avec un seul destinataire whitelisté.
- **Token leakage** : le token apparaît dans l'URL et donc dans les logs du reverse proxy. Mitigation : 1) on configure le reverse proxy pour masquer les chemins `/rapport/*` dans les logs d'accès, 2) le token reste valable 30 jours seulement, 3) en V1.1 on ajoutera une révocation explicite via une route `POST /rapport/:token/revoke` côté admin Lunatech.
- **Pic email lors d'un test** : un test de charge ou un script de seed qui termine 100 audits en boucle déclencherait 100 envois Resend. Mitigation : `EMAIL_PROVIDER=stub` par défaut en dev et en CI, Resend uniquement en staging et prod.
- **Collision token** : 256 bits rendent la collision impraticable (10^77 valeurs). L'index unique en base attrape le cas théorique et lève une erreur claire que le caller retentera une fois.
- **Divergence FR/EN dans les TOML** : risque qu'une clé soit ajoutée d'un côté et oubliée de l'autre. Mitigation : test unitaire à `cargo test` qui compare les ensembles de clés et fait échouer la build. Documenté dans la section Tests.
- **Qualité éditoriale EN** : la traduction EN initiale peut être maladroite. Mitigation : la copie EN vit dans `locales/en.toml`, reviewable par marketing après merge, sans toucher au code. La modification ne déclenche pas de recompilation lourde (juste un redémarrage du serveur).
- **Em dash plus tentant en EN** : la typographie anglaise utilise spontanément le tiret cadratin (codepoint U+2014). Mitigation : test canary spécifique sur `locales/en.toml` et sur le PDF EN rendu.
- **Tower-sessions** : si la crate n'est pas encore présente, son intégration ajoute un chantier de plus. Mitigation : à vérifier dans `Cargo.toml` avant `/tasks`. Si déjà présent, zéro effort.

## Questions ouvertes (décisions produit à trancher avant `/tasks`)

Décisions actées (n'apparaissent plus comme questions ouvertes) :

- **White label** : pas de white label en V1, branding Lunatech standard. Acté 2026-05-30 dans la spec.
- **Fournisseur email** : Resend, via `reqwest` brut. Acté dans ce plan. Postmark reste l'alternative la plus proche en cas de bascule.
- **Gap de perception dans le PDF** : inclus en V1. Section placée juste après la comparaison sectorielle et avant les forces et écarts. Acté 2026-05-30 (AC #22 à #24).
- **Numéro de référence d'audit** : format `LUNA-YYYYMMDD-XXXXXX`, dérivation BLAKE3 + base32 Crockford, rendu en couverture, pied de page et email. Acté 2026-05-30 (AC #25 et #26).
- **Email du client dans le PDF** : jamais affiché, ni en contenu, ni en métadonnées. Acté 2026-05-30 (AC #27).
- **Fuseau horaire de la portion `YYYYMMDD`** : UTC. Acté 2026-05-30.
- **Page "Prochaines étapes avec Lunatech"** : incluse en V1 sous forme d'une demi-page statique placée entre `plan_30_60_90.typ` et `methodologie.typ`. Trois modalités d'accompagnement, un contact email unique, mention "offert et sans engagement". Pas de superlatif. Pas de personnalisation par score, reporté V2. Copie FR vivant directement dans `templates/report/cta.typ`. Email de contact configurable via `LUNATECH_CONTACT_EMAIL` (défaut `ai-audit@lunatech.com`). Acté 2026-05-30 (AC #28).
- **Contenu rédactionnel du mail** : brouillon rédigé par l'agent (sujet, corps HTML, version texte, signature), versionné dans `templates/email/<locale>/`, à relire par marketing après merge dans les deux langues. Pas de blocage pour `/tasks`. Acté 2026-05-30.
- **URL canonique METR RCT 2025** : `https://arxiv.org/abs/2507.09089` ("Measuring the Impact of Early-2025 AI on Experienced Open-Source Developer Productivity", Becker, Rush, Barnes, Rein, 2025). URL alternative billet officiel : `https://metr.org/blog/2025-07-10-early-2025-ai-experienced-os-dev-study/`. Le rapport PDF cite l'URL arXiv, et `RESEARCH_BASE.md` doit être mis à jour en conséquence (tâche dédiée dans `/tasks`). Acté 2026-05-30.
- **Portée bilingue FR + EN** : actée dans la spec et répercutée dans ce plan. Stratégie i18n maison clés-valeurs, session côté serveur, locale figée à l'envoi de l'email. Acté 2026-05-30.
- **Validation marketing de la traduction EN** : brouillon par l'agent à la création des TOML (`locales/en.toml`, templates email EN), relecture marketing après merge en parallèle des tâches de code. Bloquant pour la mise en prod EN mais pas pour `/tasks` ni pour l'implémentation. Modèle identique pour les copies FR. Acté 2026-05-30.

Plus aucune question ouverte bloquante avant `/tasks`.

## Estimation

- Taille rapport PDF : environ 1 050 lignes de Rust (dont 350 de tests, incluant `perception`, `reference`, et l'adaptation des modules au passage de `Locale`) + 460 lignes de templates Typst (squelette unique, libellés résolus via `data.strings`) + 30 lignes de modifications dans `routes/report.rs` et `error.rs`.
- Aucune ligne de Rust dynamique ajoutée pour la page CTA elle-même (copie via les sections `[cta]` des TOML). Seules 5 lignes environ dans `AppConfig` pour `LUNATECH_CONTACT_EMAIL` et son injection dans le payload `data.json`.
- Taille envoi email et lien tokenisé : environ 400 lignes de Rust (dont 150 de tests, incluant les assertions FR/EN sur le sujet, le corps, et la persistance de `report_token_locale`) + 160 lignes de templates Askama (HTML + texte FR + HTML + texte EN + pages publiques FR et EN) + 12 lignes de migration SQL (ajout de `report_token_locale`) + 30 lignes de modifications dans `config.rs` et le handler de fin d'audit.
- Taille internationalisation FR + EN : environ 350 lignes de Rust (module `i18n/`, extracteur `LocaleExt`, parsing TOML, route `POST /preferences/locale`) dont 150 de tests (parité des clés, canary FR/EN, extracteur, redirection, verrouillage locale tokenisée) + environ 480 lignes de TOML (`locales/fr.toml` + `locales/en.toml` ensemble, sections `report`, `email`, `cta`, `results_page`, `errors`) + 60 lignes de modifications dans `templates/report/` pour passer aux références `data.strings.*` + 30 lignes pour le sélecteur HTMX dans `templates/results.html` et son équivalent EN.
- Effort cumulé : 24 à 32 heures (avant : 18 à 24, ajout i18n et bilingue : +6 à +8). Détail : 4 h sur `TypstWorld`, 3 h sur Resend + token + route publique, 1 h sur `report::reference`, 1 h sur `cta.typ`, **2 h** sur le module `i18n` et l'extracteur `LocaleExt`, **2 h** sur la rédaction et la relecture des deux fichiers `locales/*.toml` (FR + EN), **1 h** sur la duplication des templates email FR/EN et des pages publiques, **1 h** sur le sélecteur de langue HTMX et la route `POST /preferences/locale`, **1 h** sur la migration SQL `report_token_locale` et son intégration handler, **1 h** sur les tests canary et de parité.
- Nombre de tâches estimées : 27 à 34 tâches atomiques (avant : 21 à 27, ajout i18n : +6 à +7, dont mise à jour de `CLAUDE.md` pour acter la portée bilingue).

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
