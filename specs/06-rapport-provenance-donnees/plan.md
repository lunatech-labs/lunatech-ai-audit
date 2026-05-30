# Plan : Section provenance des donnees dans le rapport PDF

**Spec** : `specs/06-rapport-provenance-donnees/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Resume des decisions

Cette feature est purement restitutive et n'ajoute aucune dependance. Elle lit pour la premiere fois le champ `enrichment` de l'`Assessment` dans `ReportData::build`, le projette en une liste typee de sources avec un etat parmi trois, puis ajoute une section Typst qui boucle sur cette liste, sur le modele exact de `methodology.typ`. Le calcul reste cote Rust, le Typst ne fait que la mise en page.

## Architecture

Aucun nouveau module Rust. On etend le module rapport existant et on ajoute une seule section Typst.

```
src/
├── report/
│   ├── data.rs              (modifie : nouveau champ data_sources + derivation)
│   └── provenance.rs        (nouveau : derivation defensive depuis enrichment)
└── report/typst_env.rs      (modifie : enregistre la nouvelle section .typ)

templates/report/
├── report.typ               (modifie : import + appel de la section)
└── sections/
    └── data_provenance.typ  (nouveau : mise en page de la section)
```

Le choix d'un fichier `provenance.rs` separe plutot que tout mettre dans `data.rs` se justifie par la taille deja consequente de `data.rs` (plus de 1100 lignes avec ses tests) et par le fait que la derivation source par source est une logique cohesive et testable en isolation. `data.rs` se contente d'appeler `provenance::derive(&assessment.enrichment)` et de poser le resultat dans le champ `data_sources`.

## Modele de donnees

### Structs et enum (cote Rust)

```rust
// src/report/provenance.rs

/// Etat de restitution d'une source publique dans le rapport.
/// Trois etats distincts exiges par la spec (AC 4, AC 5).
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    /// Interrogee, signal exploitable trouve.
    Contributive,
    /// Interrogee, rien d'exploitable renvoye.
    SansResultat,
    /// Pas pu etre interrogee (non branchee, cle absente ou null).
    NonInterrogee,
}

/// Une source publique restituee dans la section provenance.
#[derive(Debug, Clone, Serialize)]
pub struct DataSource {
    /// Nom lisible affiche au client (ex "INSEE Sirene").
    pub label: String,
    /// Ce que la source apporte a l'audit, phrase courte FR.
    pub contribution: String,
    /// Etat parmi les trois.
    pub state: SourceState,
    /// Libelle FR de l'etat (porte l'information, jamais la seule couleur).
    pub state_label: String,
    /// Resume factuel court du signal, present seulement si Contributive.
    /// Borne : derive de champs structures, jamais du contenu brut scrape.
    pub summary: Option<String>,
}
```

Le champ ajoute a `ReportData` :

```rust
pub struct ReportData {
    // ... champs existants ...
    /// Provenance des donnees : une entree par source publique prevue.
    pub data_sources: Vec<DataSource>,
}
```

`state_label` est precalcule cote Rust (pas un mapping dans le Typst) pour rester coherent avec le pattern existant ou tous les libelles FR vivent dans `data.rs` (`gap_zone_label`, `level_label`). Le Typst ne fait jamais de logique de libelle.

Pas de schema SQL. La donnee `enrichment` est deja persistee, on ne touche ni a la table ni aux migrations.

### Ordre canonique des sources

La section liste TOUTES les sources prevues, dans un ordre fixe et stable, qu'elles aient contribue ou non (reponse a la question ouverte de la spec : on liste tout avec l'etat, pour materialiser la triangulation sans masquer les trous). Ordre propose, du plus structurel au plus exploratoire :

1. INSEE Sirene (cle `sirene`)
2. France Travail (cle `france_travail`)
3. GitHub (cle `github`)
4. BODACC (cle `bodacc`)
5. Site web de l'entreprise (cle `website`)

La cle `company` (identification via Recherche d'Entreprises) n'est pas restituee comme source distincte : elle sert a identifier l'entreprise et son contenu est deja visible dans l'en-tete du rapport (nom, SIREN, secteur). L'inclure ferait doublon. Decision a confirmer en revue, mais par defaut on l'exclut.

## Derivation des trois etats

C'est le point d'architecture central. La regle generale, defensive :

```
cle absente ou null dans enrichment           -> NonInterrogee
objet present mais "vide" selon la source      -> SansResultat
objet present avec au moins un signal porteur  -> Contributive
```

Le cas piege est France Travail : le stub renvoie un objet present rempli de zeros (`total_offers: 0`, etc.), donc `.ok()` le persiste comme objet non null. Une heuristique naive le classerait "SansResultat", ce qui violerait l'AC 5 (il doit etre "NonInterrogee").

### Decision pour la V1 : heuristique, pas de marqueur de schema

On ne modifie pas le schema d'enrichment pour ajouter un marqueur explicite `queried: bool`. Raison : la spec 06 est hors scope sur le branchement de France Travail (couvert par spec 07), et toucher le blob `enrichment` dans `enrich.rs` deborderait. Une heuristique suffit et reste robuste tant que France Travail est un stub :

- Pour France Travail specifiquement, l'etat est `NonInterrogee` si les credentials ne sont pas configures. Or `ReportData::build` recoit deja `&AppConfig`. On lit donc `config.france_travail_client_id.is_none()` pour decider : credentials absents => `NonInterrogee`, peu importe le contenu du blob. C'est fidele a la realite (le stub renvoie zero precisement parce que les credentials manquent) et ne depend pas d'une heuristique fragile sur le contenu.
- Si un jour France Travail est branche (spec 07) et que les credentials existent, l'objet a zero deviendra legitimement `SansResultat`, ce qui sera correct.

Cette approche evite un faux signal et reste alignee sur le code existant sans rien casser. Le passage de `config` a `provenance::derive` est deja disponible dans `build`.

```
provenance::derive(config, enrichment) :
  pour chaque source dans l'ordre canonique :
    valeur = enrichment.get(cle)
    si france_travail et config.france_travail_client_id.is_none() :
        etat = NonInterrogee
    sinon si valeur absente ou null :
        etat = NonInterrogee
    sinon :
        signal = parse defensif du sous objet (serde_json::from_value tolerant)
        si has_signal(signal) :
            etat = Contributive ; summary = resume(signal)
        sinon :
            etat = SansResultat
```

Le parse defensif n'utilise jamais `unwrap` : on lit les sous champs via `Value::get` et `as_*`, ou via `serde_json::from_value::<T>(...).ok()` qui retombe sur `None` en cas de structure inattendue. Champ absent => l'etat se degrade vers `SansResultat` ou `NonInterrogee`, jamais de panic (graceful degradation, CLAUDE.md).

### Predicat "signal porteur" et resume factuel par source

Resume borne, derive uniquement de champs structures (jamais de texte brut scrape, mitigation du risque de la spec). Les libelles ci dessous sont indicatifs et seront affines par rust-coder.

| Source | Porteur si | Resume factuel (exemples bornes) |
|---|---|---|
| INSEE Sirene | `naf_code` ou `size_bucket` ou `created_year` present | "Secteur et tranche d'effectif identifies, entreprise creee en AAAA." |
| France Travail | `total_offers > 0` (et credentials presents) | "N offres d'emploi analysees, dont M orientees data ou AI." |
| GitHub | `org_login` present | "Organisation publique trouvee, N depots dont M orientes data ou AI." |
| BODACC | `recent_announcements > 0` | "N annonces legales recentes analysees." plus drapeaux booleens en clair. |
| Site web | `mentions_ai` ou `has_tech_blog` ou `has_careers_page` ou `detected_tech` non vide | "Site analyse : indices de stack technique et de communication tech." |

Pour le site web, on ne recopie aucun extrait de page : on restitue des constats booleens et des noms de technos deja normalises dans `WebsiteSignals.detected_tech` (liste fermee cote scraper). Pas de contenu libre.

## API surface

Aucune route HTTP nouvelle. La feature n'expose qu'une fonction publique de module et un champ serialise.

| Element | Signature | Description |
|---|---|---|
| `provenance::derive` | `fn derive(config: &AppConfig, enrichment: &serde_json::Value) -> Vec<DataSource>` | Projette le blob enrichment en liste de sources restituees. Pure, testable. |
| `ReportData.data_sources` | `Vec<DataSource>` | Champ racine serialise, consomme par `data_provenance.typ`. |

## Flux principal

```
Generation PDF (deja existant)
  -> ReportData::build(config, assessment, score, recs, medians)
       -> provenance::derive(config, &assessment.enrichment)   [NOUVEAU]
            lit la cle company/sirene/france_travail/github/bodacc/website
            applique la regle des 3 etats (heuristique + config FT)
            -> Vec<DataSource>
       -> data.data_sources = Vec<DataSource>
  -> serde_json::to_string(&data)  (champ data_sources inclus)
  -> LunatechWorld::with_inputs(json)
  -> report.typ : #data-provenance(data, brand)               [NOUVEAU]
       boucle sur data.data_sources, rend label, contribution,
       pill d'etat, summary si present
  -> PDF
```

## Placement dans report.typ et pagination

La section est inseree APRES le plan d'action et AVANT la methodologie. Justification : la methodologie cloture le document sur les references academiques ; la provenance des donnees operationnelles est logiquement le pas avant, elle prolonge le plan d'action en disant sur quelles donnees tout cela repose. Ordre final :

```
cover -> summary -> score -> dimensions -> usecase -> action_plan
      -> data_provenance  [NOUVEAU]  -> methodology
```

Impact pagination : on ajoute un `#pagebreak()` apres `action-plan` et la nouvelle section. Le rapport passe potentiellement de 8 a 12 pages vers une borne haute plus tendue. Mitigation : mise en page compacte (un bloc serre par source, filet or fin en separateur, pas de page dediee par source). Les tests de borne (`rapport_riche_ne_depasse_pas_douze_pages`) devront etre re-verifies ; si la borne 12 saute, rust-coder densifie la section (taille caption pour les resumes, espacements reduits) plutot que d'elargir la fourchette.

## Le nouveau template .typ

`templates/report/sections/data_provenance.typ`, calque sur `methodology.typ` :

```typst
#import "/theme.typ": *
#import "/components.typ": *

#let data-provenance(data, brand) = {
  section-title("Provenance des donnees")
  text(size: size-body, fill: body-fill, [Phrase d'intro FR sur la triangulation.])
  v(8pt)
  for src in data.data_sources {
    block(width: 100%, above: 6pt, below: 6pt, {
      // nom + pill d'etat (pill existe deja dans components.typ)
      grid(columns: (1fr, auto),
        text(weight: "semibold", fill: body-fill, src.label),
        pill(src.state_label, color: /* selon etat */),
      )
      text(size: size-caption, fill: text-muted, src.contribution)
      // summary seulement si non vide
      // (en Typst : if src.summary != none { ... })
    })
    rule-gold()
  }
}
```

Enregistrement obligatoire dans `src/report/typst_env.rs`, tableau `REPORT_TEMPLATE_SOURCES`, par ajout d'un couple :

```rust
(
    "/sections/data_provenance.typ",
    include_str!("../../templates/report/sections/data_provenance.typ"),
),
```

et import plus appel dans `report.typ` (`#import "/sections/data_provenance.typ": data-provenance`).

### Usage des jetons de theme

La section n'introduit AUCUNE couleur en dur. Elle reutilise les helpers et jetons existants de `theme.typ` et `components.typ` : `section-title`, `rule-gold`, `pill`, `body-fill`, `text-muted`, `size-body`, `size-caption`. Le `pill` d'etat prend une couleur d'accent issue des jetons (`gold` pour contributive, un jeton neutre pour sans resultat, idem pour non interrogee), jamais un hex. L'information d'etat est portee par `state_label` en texte, pas par la seule couleur (accessibilite, DESIGN_SYSTEM.md). Quand la refonte ivoire et bordeaux de la spec 08 redefinira ces jetons, la section suivra sans modification, puisqu'elle ne reference que des noms de jetons.

## Bilingue FR / EN

La V1 produit le francais uniquement, par alignement strict sur ce que font toutes les sections existantes (`methodology.typ`, `summary.typ`, etc. sont en FR codees en dur). Les sections du rapport ne sont pas encore bilingues a ce stade ; introduire le bilinguisme dans la seule section provenance creerait une incoherence. L'AC 8 ("coherente en francais et en anglais") est donc lue comme "la section ne contient rien qui casse en mode anglais le jour ou le rapport sera traduit", pas comme une exigence de double rendu V1. A confirmer en revue. Si le bilinguisme rapport global existe deja par ailleurs, rust-coder branchera les libelles sur le meme mecanisme.

## Erreurs

Aucune variante nouvelle dans `AppError`. La derivation est infaillible par conception : elle retourne toujours un `Vec<DataSource>`, eventuellement avec toutes les sources en `NonInterrogee` si l'enrichment est vide. Pas de `Result`, donc pas de `?` ni de nouvelle erreur. C'est la traduction directe de la degradation gracieuse.

## Strategie de tests

### Unit (dans `src/report/provenance.rs`)

- `derive` sur un enrichment complet et riche : chaque source attendue presente, sirene/github/bodacc/website en `Contributive` avec `summary` non vide.
- Les trois etats sur un meme appel : un cas qui produit a la fois Contributive, SansResultat et NonInterrogee, et on verifie le triplet exact.
- France Travail credentials absents : `NonInterrogee` meme si le blob contient l'objet a zeros (verrouille l'AC 5 et le piege du stub).
- France Travail credentials presents mais total_offers a 0 : `SansResultat` (preuve que la regle bascule correctement quand la source sera branchee).
- Enrichment vide (`{}`) : toutes les sources en `NonInterrogee`, aucune panique, `summary` toujours `None`.
- Enrichment partiel (cle present mais sous champs absents, ex `github: {}`) : pas de panique, etat `SansResultat`, pas de `summary`.
- Enrichment avec types inattendus (ex `github: 42` ou `sirene: "texte"`) : parse defensif, pas de panique, `SansResultat` ou `NonInterrogee`.
- Aucun texte genere ne contient d'em dash ni d'emoji (meme garde que les tests existants de `data.rs`).

### Integration (dans `src/report/data.rs` et `src/report/typst_env.rs`)

- Etendre `serialisation_typst_champs_stables` : ajouter `"data_sources"` a la liste des champs racine verrouilles (contrat avec le template).
- Verifier que `data_sources` est un tableau et que chaque entree expose `label`, `contribution`, `state`, `state_label`.
- Dans `typst_env.rs`, le test de compilation du rapport complet doit continuer a passer avec la section ajoutee, et les bornes 8 a 12 pages doivent tenir (`rapport_complet`, `rapport_riche_ne_depasse_pas_douze_pages`, `rapport_partiel_sans_use_case_compile`).
- `templates_report_sans_em_dash` : etendre le tableau a `data_provenance.typ`.
- Presence dans le texte rendu : le titre "Provenance des donnees" et au moins un libelle de source (ex "Sirene") apparaissent dans un rapport complet.
- Cas degrade : un rapport dont `enrichment` est vide compile, la section affiche les sources en non interrogee, aucune page vide, document toujours dans 8 a 12 pages.

### End to end (manuel, cargo run)

- Generer le PDF de l'audit de demonstration (seed) et verifier visuellement la section : trois etats lisibles, theme respecte, pas de debordement de pagination, pas de regression sur les autres sections ni sur la page de resultats.

## Migration et compatibilite

- `ReportData` gagne un champ : tout appelant qui construit un `ReportData` via `build` est inchange (le champ est rempli en interne). Aucun autre point de construction n'existe.
- Le test `serialisation_typst_champs_stables` referencera le nouveau champ : c'est une modification attendue, pas une regression.
- Le champ `enrichment` etait jusqu'ici ignore par le rapport : on commence a le lire, sans modifier sa production dans `enrich.rs` ni son schema. Aucun impact sur la collecte ni sur la base.
- Aucun impact sur le scoring (la section est purement restitutive, hors scope de la spec confirme).
- Le seed de demonstration : son `enrichment` sera restitue tel quel ; si le seed contient un blob vide ou partiel, la section se degrade proprement.

## Estimation

- Taille : environ 180 a 220 lignes de Rust (dont environ la moitie de tests dans `provenance.rs`), plus environ 45 lignes de Typst pour `data_provenance.typ`, plus environ 10 lignes de cablage (`typst_env.rs`, `report.typ`, champ et appel dans `data.rs`).
- Effort : environ 4 a 6 heures cumulees, dont une part notable sur la verification de pagination et l'ajustement de densite.
- Nombre de taches estimees : environ 6 (struct et enum, derivation et resumes, cablage data.rs, template Typst, enregistrement et ordre dans report.typ, tests et pagination).

## Suite

Pour decomposer en taches, lancer `/tasks` dans Claude Code.
