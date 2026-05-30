# Plan : Section provenance des donnees dans le rapport PDF

**Spec** : `specs/06-rapport-provenance-donnees/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30 (mise a jour V1.1)

## Resume des decisions

Cette feature est purement restitutive et n'ajoute aucune dependance. Elle projette le champ `enrichment` de l'`Assessment` en une liste typee de sources, chacune avec un etat parmi trois, puis ajoute une section Typst qui boucle sur cette liste sur le modele exact de `methodology.typ`. Le calcul reste cote Rust, le Typst ne fait que la mise en page.

Deux points ont change depuis la premiere redaction du plan :

1. **France Travail est desormais implemente (spec 07 livree).** Le module `src/enrichment/france_travail.rs` ecrit maintenant un champ `outcome` de type `FranceTravailOutcome` (serialise snake_case : `not_queried`, `no_match`, `matched`) dans le blob `enrichment.france_travail`. La derivation de l'etat de cette source lit donc directement `outcome` et ne repose plus sur l'heuristique `config.france_travail_client_id.is_none()`. Cette heuristique devient un simple repli de compatibilite ascendante pour les audits legacy persistes avant la spec 07 (blob sans champ `outcome`).

2. **La spec 10 sera implementee AVANT la spec 06.** C'est la spec 10 qui introduit la premiere lecture de `enrichment` dans `ReportData::build`, le module pur `src/models/company_profile.rs` et le champ racine `company`. La spec 06 n'introduit donc plus cette premiere lecture : elle AJOUTE son propre champ racine `data_sources` a cote du champ `company` deja pose par 10, et garde sa derivation dans un module separe `src/report/provenance.rs` aux finalites disjointes. Le resume de la source INSEE est reformule pour ne pas dupliquer les faits entreprise deja affiches par le bloc `company` de 10.

## Architecture

Aucun nouveau module Rust de domaine. On etend le module rapport existant et on ajoute une seule section Typst.

```
src/
├── report/
│   ├── data.rs              (modifie : nouveau champ data_sources + appel derive)
│   └── provenance.rs        (nouveau : derivation defensive depuis enrichment)
└── report/typst_env.rs      (modifie : enregistre la nouvelle section .typ)

templates/report/
├── report.typ               (modifie : import + appel de la section)
└── sections/
    └── data_provenance.typ  (nouveau : mise en page de la section)
```

Le choix d'un fichier `provenance.rs` separe plutot que tout mettre dans `data.rs` se justifie par la taille deja consequente de `data.rs` (plus de 1100 lignes avec ses tests) et par le fait que la derivation source par source est une logique cohesive et testable en isolation. `data.rs` se contente d'appeler `provenance::derive(...)` et de poser le resultat dans le champ `data_sources`.

`provenance.rs` reste distinct de `models/company_profile.rs` (introduit par 10), car les finalites sont disjointes : 06 repond a "quelles sources et dans quel etat", 10 repond a "quels faits sur l'entreprise". Les deux lisent le meme blob `enrichment`, aucun ne le mute. `build` appelle les deux derivations en sequence.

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

Le champ ajoute a `ReportData`, a cote du champ `company` deja pose par la spec 10 :

```rust
pub struct ReportData {
    pub meta: ReportMeta,          // inchange
    pub company: CompanyProfile,   // ajoute par la spec 10
    pub data_sources: Vec<DataSource>, // ajoute par la spec 06
    // ... reste inchange ...
}
```

`state_label` est precalcule cote Rust (pas un mapping dans le Typst) pour rester coherent avec le pattern existant ou tous les libelles FR vivent cote Rust (`gap_zone_label`, `level_label`). Le Typst ne fait jamais de logique de libelle.

Pas de schema SQL. La donnee `enrichment` est deja persistee, on ne touche ni a la table ni aux migrations.

### Ordre canonique des sources

La section liste TOUTES les sources prevues, dans un ordre fixe et stable, qu'elles aient contribue ou non (reponse a la question ouverte de la spec : on liste tout avec l'etat, pour materialiser la triangulation sans masquer les trous). Ordre propose, du plus structurel au plus exploratoire :

1. INSEE Sirene (cle `sirene`)
2. France Travail (cle `france_travail`)
3. GitHub (cle `github`)
4. BODACC (cle `bodacc`)
5. Site web de l'entreprise (cle `website`)

La cle `company` (identification via Recherche d'Entreprises) n'est pas restituee comme source distincte : elle sert a identifier l'entreprise et son contenu est deja visible dans le bloc `company` de la couverture (spec 10) et l'en-tete du rapport. L'inclure ferait doublon. Decision a confirmer en revue, mais par defaut on l'exclut.

## Derivation des trois etats

C'est le point d'architecture central. La regle generale, defensive :

```
cle absente ou null dans enrichment           -> NonInterrogee
objet present mais "vide" selon la source      -> SansResultat
objet present avec au moins un signal porteur  -> Contributive
```

### France Travail : lecture directe de outcome (change depuis la V1)

Depuis la livraison de la spec 07, `src/enrichment/france_travail.rs` ecrit dans `enrichment.france_travail` un champ `outcome` de type `FranceTravailOutcome`, serialise en snake_case. C'est la source de verite de l'etat de cette source, et elle remplace l'heuristique provisoire `config.france_travail_client_id.is_none()`.

Mapping direct `outcome` vers `SourceState` :

| `outcome` (snake_case) | `SourceState` |
|---|---|
| `not_queried` | NonInterrogee |
| `no_match` | SansResultat |
| `matched` | Contributive |

Repli de compatibilite ascendante : pour les audits legacy persistes AVANT la spec 07, le blob `enrichment.france_travail` peut exister sans champ `outcome` (ancien format a zeros), ou la cle peut etre absente. Dans ces deux cas, `outcome` n'est pas lisible. On retombe alors sur l'ancienne heuristique : si `config.france_travail_client_id.is_none()` ou si l'objet est absent ou vide, on classe `NonInterrogee`. Ce repli ne sert qu'aux audits anterieurs et disparaitra naturellement quand ils auront ete regeneres. Pour tout audit produit depuis la spec 07, c'est `outcome` qui prime.

```
france_travail :
  si enrichment.france_travail.outcome lisible :
      etat = map(outcome)   // not_queried / no_match / matched
  sinon (audit legacy, pas de champ outcome) :
      si config.france_travail_client_id.is_none() ou objet absent/vide :
          etat = NonInterrogee
      sinon :
          etat = SansResultat   // tres rare, format legacy avec donnees
```

### Regle generale pour les autres sources

```
provenance::derive(config, enrichment) :
  pour chaque source dans l'ordre canonique :
    valeur = enrichment.get(cle)
    si source == france_travail :
        appliquer la regle outcome ci-dessus (repli config en compat)
    sinon si valeur absente ou null :
        etat = NonInterrogee
    sinon :
        signal = parse defensif du sous objet (serde_json::from_value tolerant)
        si has_signal(signal) :
            etat = Contributive ; summary = resume(signal)
        sinon :
            etat = SansResultat
```

Le parse defensif n'utilise jamais `unwrap` : on lit les sous champs via `Value::get` et `as_*`, ou via `serde_json::from_value::<T>(...).ok()` qui retombe sur `None` en cas de structure inattendue. Champ absent => l'etat se degrade vers `SansResultat` ou `NonInterrogee`, jamais de panic (graceful degradation, CLAUDE.md). La signature de `derive` garde `&AppConfig` en parametre uniquement pour le repli de compatibilite France Travail.

### Predicat "signal porteur" et resume factuel par source

Resume borne, derive uniquement de champs structures (jamais de texte brut scrape, mitigation du risque de la spec). Les libelles ci dessous sont indicatifs et seront affines par rust-coder.

| Source | Porteur si | Resume factuel (exemples bornes) |
|---|---|---|
| INSEE Sirene | `naf_code` ou `size_bucket` ou `created_year` present | "Donnees structurelles INSEE recuperees." (voir note ci-dessous, pas de recopie des valeurs) |
| France Travail | `outcome == matched` | "N offres rattachees analysees, dont M orientees AI et K orientees data." (cite `matched_offers`, `ai_offers_count`, `data_offers_count` reellement peuples depuis spec 07) |
| GitHub | `org_login` present | "Organisation publique trouvee, N depots dont M orientes data ou AI." |
| BODACC | `recent_announcements > 0` | "N annonces legales recentes analysees." plus drapeaux booleens en clair. |
| Site web | `mentions_ai` ou `has_tech_blog` ou `has_careers_page` ou `detected_tech` non vide | "Site analyse : indices de stack technique et de communication tech." |

**Note INSEE (non redondance avec la spec 10).** Le bloc `company` de la spec 10 affiche deja le secteur, la taille, l'annee de creation et l'adresse sur la couverture. Le resume de provenance INSEE NE DOIT PAS repeter ces memes faits mot pour mot. Il reste centre sur l'etat de la source et un signal minimal de provenance, par exemple "Donnees structurelles INSEE recuperees", sans recopier le secteur ni l'annee. La finalite est de prouver que la source a contribue, pas de re-afficher le fait deja visible ailleurs.

Pour France Travail, le resume cite des compteurs structures (`matched_offers`, `ai_offers_count`, `data_offers_count`), pas de texte d'offre brut. Pour le site web, on ne recopie aucun extrait de page : on restitue des constats booleens et des noms de technos deja normalises dans `WebsiteSignals.detected_tech` (liste fermee cote scraper).

## API surface

Aucune route HTTP nouvelle. La feature n'expose qu'une fonction publique de module et un champ serialise.

| Element | Signature | Description |
|---|---|---|
| `provenance::derive` | `fn derive(config: &AppConfig, enrichment: &serde_json::Value) -> Vec<DataSource>` | Projette le blob enrichment en liste de sources restituees. Pure, testable. `config` n'est utilise que pour le repli France Travail legacy. |
| `ReportData.data_sources` | `Vec<DataSource>` | Champ racine serialise, consomme par `data_provenance.typ`. |

## Flux principal

```
Generation PDF (deja existant)
  -> ReportData::build(config, assessment, score, recs, medians)
       -> company_profile::derive(assessment, current_year)    [introduit par spec 10]
            -> data.company = CompanyProfile
       -> provenance::derive(config, &assessment.enrichment)    [NOUVEAU spec 06]
            lit sirene/france_travail/github/bodacc/website
            france_travail : map(outcome) avec repli config legacy
            autres : regle des 3 etats (parse defensif)
            -> Vec<DataSource>
       -> data.data_sources = Vec<DataSource>
  -> serde_json::to_string(&data)  (champs company ET data_sources inclus)
  -> LunatechWorld::with_inputs(json)
  -> report.typ : #data-provenance(data, brand)                 [NOUVEAU spec 06]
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

Impact pagination : on ajoute un `#pagebreak()` apres `action-plan` et la nouvelle section. Mise en page compacte (un bloc serre par source, filet or fin en separateur, pas de page dediee par source).

**Budget de pagination partage avec la spec 10.** La fourchette 8 a 12 pages doit etre validee avec 06 ET 10 ENSEMBLE, pas isolement. La spec 10 ajoute deux a trois lignes a la couverture (impact faible) ; la spec 06 ajoute une section entiere (impact fort sur la borne 12 pages). Le test de borne (`rapport_riche_ne_depasse_pas_douze_pages`) doit etre execute sur le cumul des deux features, une fois les deux livrees. Si la borne 12 saute apres l'ajout combine, rust-coder densifie la section provenance (taille caption pour les resumes, espacements reduits) plutot que d'elargir la fourchette.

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

La V1 produit le francais uniquement, par alignement strict sur ce que font toutes les sections existantes (`methodology.typ`, `summary.typ`, `cover.typ` sont en FR codees en dur, posture confirmee par le plan 10). Introduire le bilinguisme dans la seule section provenance creerait une incoherence. L'AC 8 ("coherente en francais et en anglais") est donc lue comme "la section ne contient rien qui casse en mode anglais le jour ou le rapport sera traduit", pas comme une exigence de double rendu V1. A confirmer en revue. Si le bilinguisme rapport global existe deja par ailleurs, rust-coder branchera les libelles sur le meme mecanisme.

## Erreurs

Aucune variante nouvelle dans `AppError`. La derivation est infaillible par conception : elle retourne toujours un `Vec<DataSource>`, eventuellement avec toutes les sources en `NonInterrogee` si l'enrichment est vide. Pas de `Result`, donc pas de `?` ni de nouvelle erreur. C'est la traduction directe de la degradation gracieuse.

## Strategie de tests

### Unit (dans `src/report/provenance.rs`)

- `derive` sur un enrichment complet et riche : chaque source attendue presente, sirene/github/bodacc/website en `Contributive` avec `summary` non vide.
- Les trois etats sur un meme appel : un cas qui produit a la fois Contributive, SansResultat et NonInterrogee, et on verifie le triplet exact.
- France Travail `outcome: not_queried` : `NonInterrogee` (AC 5, lecture directe du nouveau champ spec 07).
- France Travail `outcome: no_match` : `SansResultat`.
- France Travail `outcome: matched` : `Contributive`, `summary` cite `matched_offers`, `ai_offers_count`, `data_offers_count`.
- France Travail legacy sans champ `outcome` et `france_travail_client_id` absent : repli en `NonInterrogee` (verrouille la compatibilite ascendante).
- Enrichment vide (`{}`) : toutes les sources en `NonInterrogee`, aucune panique, `summary` toujours `None`.
- Enrichment partiel (cle present mais sous champs absents, ex `github: {}`) : pas de panique, etat `SansResultat`, pas de `summary`.
- Enrichment avec types inattendus (ex `github: 42` ou `sirene: "texte"`, ou `france_travail.outcome` non lisible) : parse defensif, pas de panique, retombe sur `SansResultat`, `NonInterrogee` ou le repli.
- Resume INSEE en cas Contributive : ne contient ni le code NAF ni l'annee de creation en clair (verrouille la non-redondance avec le bloc `company` de la spec 10).
- Aucun texte genere ne contient d'em dash ni d'emoji (meme garde que les tests existants de `data.rs`).

### Integration (dans `src/report/data.rs` et `src/report/typst_env.rs`)

- Etendre `serialisation_typst_champs_stables` : ajouter `"data_sources"` a la liste des champs racine verrouilles, A COTE de `"company"` ajoute par la spec 10. Modification attendue, pas une regression. Coordination : 10 etant livree avant, le test contiendra deja `"company"` quand 06 y ajoute `"data_sources"`, ce qui limite les conflits sur le meme test.
- Verifier que `data_sources` est un tableau et que chaque entree expose `label`, `contribution`, `state`, `state_label`.
- Dans `typst_env.rs`, le test de compilation du rapport complet doit continuer a passer avec la section ajoutee, et les bornes 8 a 12 pages doivent tenir SUR LE CUMUL 06 plus 10 (`rapport_complet`, `rapport_riche_ne_depasse_pas_douze_pages`, `rapport_partiel_sans_use_case_compile`).
- `templates_report_sans_em_dash` : etendre le tableau a `data_provenance.typ`.
- Presence dans le texte rendu : le titre "Provenance des donnees" et au moins un libelle de source (ex "Sirene") apparaissent dans un rapport complet.
- Cas degrade : un rapport dont `enrichment` est vide compile, la section affiche les sources en non interrogee, aucune page vide, document toujours dans 8 a 12 pages.

### End to end (manuel, cargo run)

- Generer le PDF de l'audit de demonstration (seed) et verifier visuellement la section : trois etats lisibles, theme respecte, pas de debordement de pagination, pas de regression sur les autres sections ni sur la page de resultats.
- Verifier qu'un audit avec France Travail reellement interroge (spec 07) affiche bien `Contributive` ou `SansResultat` selon `outcome`, et qu'un audit legacy retombe proprement sur `NonInterrogee`.

## Coordination avec specs voisines

### Spec 07 (France Travail enrichment), livree

La spec 07 est implementee. `src/enrichment/france_travail.rs` expose `FranceTravailOutcome` (snake_case : `not_queried`, `no_match`, `matched`) ecrit dans `enrichment.france_travail.outcome`, plus les compteurs `matched_offers`, `ai_offers_count`, `data_offers_count` reellement peuples. La spec 06 lit `outcome` comme source de verite de l'etat France Travail. L'ancienne heuristique sur `config.france_travail_client_id` n'est conservee qu'en repli pour les audits legacy sans champ `outcome`. Aucune modification de 07 par 06.

### Spec 10 (champs entreprise rapport), a implementer AVANT 06

a) **Premiere lecture de l'enrichment.** C'est la spec 10 qui introduit la premiere lecture de `assessment.enrichment` dans `ReportData::build`, via le module pur `src/models/company_profile.rs`, et qui ajoute le champ racine `company`. La spec 06 ne presente donc plus cette lecture comme une nouveaute : elle s'appuie sur l'acces deja en place et AJOUTE son propre champ racine `data_sources` a cote de `company`. Les deux champs coexistent.

b) **Modules separes, finalites disjointes.** La derivation provenance reste dans `src/report/provenance.rs`, distinct de `src/models/company_profile.rs`. 06 repond a "quelles sources et leur etat", 10 repond a "quels faits sur l'entreprise". Les deux lisent le meme blob sans le muter. `build` appelle les deux derivations en sequence.

c) **Non-redondance de contenu.** Le bloc `company` de 10 affiche deja secteur, taille, annee de creation et adresse sur la couverture. Le resume de provenance INSEE de 06 NE DOIT PAS repeter ces faits mot pour mot. Il reste centre sur l'etat de la source avec un signal minimal ("Donnees structurelles INSEE recuperees"), sans recopier les valeurs. Un test unit verrouille cette non-redondance.

d) **Budget pagination partage.** La fourchette 8 a 12 pages se valide avec 06 ET 10 ensemble (deux ajouts de contenu au PDF), pas isolement. Voir la section pagination.

e) **Ordre d'implementation.** 10 d'abord (lecture enrichment plus champ `company`), 06 ensuite (`data_sources` plus section provenance), pour limiter les conflits sur `data.rs` et sur le test `serialisation_typst_champs_stables`.

### Spec 09 (questionnaire web)

Sans impact direct sur 06. La spec 09 consomme le module `company_profile` de 10, pas le module `provenance` de 06.

## Migration et compatibilite

- `ReportData` gagne le champ `data_sources` rempli en interne par `build` ; aucun autre point de construction n'existe, donc aucun appelant a modifier. Ce champ vient en plus du champ `company` ajoute par la spec 10.
- Le test `serialisation_typst_champs_stables` referencera le nouveau champ : modification attendue, pas une regression. La spec 10 ayant ajoute `"company"` au prealable, 06 n'ajoute que `"data_sources"`.
- France Travail : on lit `enrichment.france_travail.outcome` produit par la spec 07. Compatibilite ascendante assuree par le repli decrit plus haut pour les audits legacy sans `outcome`. Aucun audit anterieur ne provoque de panic.
- Le champ `enrichment` n'est pas mute par 06 ni par 10 : on le lit seulement, sans toucher `enrich.rs` ni le schema. Aucun impact sur la collecte ni sur la base.
- Pagination : validation conjointe 06 plus 10 sur la borne 12 pages (voir sections pagination et tests).
- Aucun impact sur le scoring (la section est purement restitutive, hors scope de la spec confirme).
- Le seed de demonstration : son `enrichment` est restitue tel quel ; si le seed contient un blob vide ou partiel, la section se degrade proprement.

## Estimation

- Taille : environ 180 a 220 lignes de Rust (dont environ la moitie de tests dans `provenance.rs`), plus environ 45 lignes de Typst pour `data_provenance.typ`, plus environ 10 lignes de cablage (`typst_env.rs`, `report.typ`, champ et appel dans `data.rs`).
- Effort : environ 4 a 6 heures cumulees, dont une part notable sur la verification de pagination conjointe avec 10 et l'ajustement de densite.
- Nombre de taches estimees : environ 6 (struct et enum, derivation et resumes avec lecture de outcome plus repli legacy, cablage data.rs, template Typst, enregistrement et ordre dans report.typ, tests et pagination).

## Suite

Pour decomposer en taches, lancer `/tasks` dans Claude Code.
