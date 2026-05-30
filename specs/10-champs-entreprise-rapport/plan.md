# Plan : Champs entreprise enrichis dans le rapport PDF

**Spec** : `specs/10-champs-entreprise-rapport/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Resume des decisions

Cette feature introduit le premier acces du rapport au champ `enrichment` de l'`Assessment`. Elle factorise la derivation des faits entreprise dans un module pur et neutre `src/models/company_profile.rs`, concu pour etre reutilise par le rapport (cette spec) ET par le questionnaire (spec soeur 09). `ReportData::build` appelle ce module pour produire un nouveau bloc `company`, en priorisant les colonnes persistees puis l'enrichment en repli, avec omission propre par `Option`. La couverture Typst affiche les nouveaux champs via le helper `field` existant. Aucune dependance nouvelle, aucun appel reseau, aucun impact scoring. La spec 10 doit etre implementee avant la spec 06, car elle pose la lecture de l'enrichment et le module de derivation sur lesquels 06 s'appuiera.

## Architecture

On evite le double emploi entre `data.rs` (deja plus de 1100 lignes) et la logique de derivation des faits entreprise. La derivation vit dans un module neutre du domaine `models`, accessible a la fois par `routes` (questionnaire, spec 09) et par `report` (cette spec). `data.rs` ne fait qu'appeler ce module et poser le resultat dans un nouveau bloc.

```
src/
├── models/
│   ├── mod.rs                 (modifie : pub mod company_profile + re-export)
│   ├── company.rs             (inchange : struct Company de reference)
│   └── company_profile.rs     (nouveau : derivation pure CompanyProfile)
├── report/
│   └── data.rs                (modifie : ReportData.company + appel derive)
└── routes/
    └── enrich.rs              (inchange : produit deja le blob enrichment)

templates/report/sections/
└── cover.typ                  (modifie : affiche annee/age + adresse)
```

### Pourquoi `src/models/company_profile.rs` et non `src/report/company_profile.rs`

Le placement sous `models` est deliberé pour le partage avec la spec 09. Le questionnaire (`src/routes/...`) ne doit pas dependre du module `report` juste pour reutiliser une derivation de profil. `models` est la couche commune deja importee par les deux (`crate::models::Assessment`, `crate::models::Company`). Mettre la derivation sous `report` forcerait le questionnaire a importer le module rapport, ce qui inverserait la dependance naturelle. Le module reste pur (aucun I/O, aucune dependance Typst ni Axum), donc sans cout pour ses deux consommateurs.

### Intention de partage avec la spec 09 (questionnaire)

`company_profile::derive` est l'API commune. La spec 09 (affichage web du profil a l'etape de confirmation) consommera la meme fonction et le meme `CompanyProfile`. La spec 09 ajoutera ses propres besoins specifiques au web (par exemple le mapping tranche INSEE vers options de la question de taille, la mention en lecture seule des signaux GitHub et site web). Ces extensions ne font pas partie de la presente spec et ne doivent pas etre ajoutees au `CompanyProfile` par 10 si elles ne servent pas au rapport. La regle : `CompanyProfile` porte les faits entreprise communs (raison sociale, siren, secteur, taille, annee de creation, age, adresse) ; tout enrichissement specifique au questionnaire reste cote 09.

## Modele de donnees

### Nouveau module `src/models/company_profile.rs`

```rust
/// Faits entreprise consolides, derives des colonnes persistees en priorite
/// puis du blob `enrichment` en repli. Pure, sans I/O, partageable entre le
/// rapport (spec 10) et le questionnaire (spec 09).
#[derive(Debug, Clone, Serialize)]
pub struct CompanyProfile {
    /// Raison sociale, toujours presente (colonne company_name obligatoire).
    pub company_name: String,
    /// SIREN, toujours present (colonne obligatoire).
    pub siren: String,
    /// Libelle lisible du secteur NAF, None si code absent partout.
    pub naf_label: Option<String>,
    /// Libelle lisible de la tranche d'effectif, None si absent partout.
    pub size_label: Option<String>,
    /// Annee de creation (enrichment uniquement, pas de colonne dediee).
    pub created_year: Option<u16>,
    /// Age en annees, calcule depuis created_year, None si annee absente.
    pub age_years: Option<u16>,
    /// Phrase de contexte courte reliant l'age a la maturite, None si age absent.
    pub age_context: Option<String>,
    /// Adresse du siege (enrichment uniquement), None si absente.
    pub address: Option<String>,
}
```

### Fonction de derivation (pure)

```rust
/// Derive le profil entreprise. Priorite stricte : colonnes persistees de
/// l'Assessment, puis repli sur le blob enrichment. Lecture defensive du JSON,
/// jamais de unwrap, jamais de panic sur type inattendu (graceful degradation).
pub fn derive(assessment: &Assessment, current_year: u16) -> CompanyProfile
```

`current_year` est injecte en parametre (pas lu en interne) pour garder la fonction pure et deterministe, donc testable sans dependre de l'horloge. L'appelant (`data.rs`) fournit l'annee courante via `chrono` comme le fait deja `today_fr`.

### Ordre de priorite par champ

| Champ | Priorite 1 (colonne) | Priorite 2 (repli enrichment) | Omission si |
|---|---|---|---|
| company_name | `assessment.company_name` | (toujours present) | jamais |
| siren | `assessment.siren` | (toujours present) | jamais |
| naf_label | `assessment.naf_code` | `enrichment.sirene.naf_code` puis `enrichment.company.naf_code` | code absent partout |
| size_label | `assessment.size_bucket` | `enrichment.sirene.size_bucket` puis `enrichment.company.size_bucket` | bucket absent partout |
| created_year | aucune colonne | `enrichment.sirene.created_year` puis `enrichment.company.created_year` | annee absente partout |
| address | aucune colonne | `enrichment.company.address` puis `enrichment.sirene.address` | adresse absente partout |

Le repli lit le blob via `serde_json::Value::pointer` / `get` et `as_str` / `as_u64`, jamais par `serde_json::from_value` sur la struct complete (un sous-champ malforme ne doit pas invalider tout le bloc). Le repli est gracieux a tous les niveaux : cle manquante, valeur `null`, ou type inattendu retombent en `None` sans panic.

### Calcul de l'age et libelle de contexte

```
age_years = current_year - created_year   si created_year <= current_year
age_years = None                          si created_year absent ou aberrant (futur)
```

L'age aberrant (annee de creation dans le futur, donnee publique incoherente) est traite comme absent : pas d'age negatif, omission propre. Le libelle de contexte est court, factuel et sobre, par exemple "Entreprise creee il y a {age} ans." Il est optionnel et n'est present que si `age_years` l'est. La source du lien age vers maturite est `specs/00-foundations/PUBLIC_DATA_SOURCES.md` (section 1, "Age entreprise -> influence le score de maturite organisationnelle"), a citer en commentaire Rust. Note : `SCORING.md` n'enonce pas ce lien explicitement, donc on ne cite que PUBLIC_DATA_SOURCES.md pour rester fidele aux sources. Le contexte reste descriptif et n'influence ni le score ni les seuils (hors scope spec, point confirme).

### Integration dans `ReportData`

On ajoute un bloc dedie plutot que de gonfler `ReportMeta`. `ReportMeta` reste l'en-tete minimal historique (compatibilite des sections existantes et du test `serialisation_typst_champs_stables`). Le nouveau bloc `company` porte les faits enrichis.

```rust
pub struct ReportData {
    pub meta: ReportMeta,          // inchange
    pub company: CompanyProfile,   // NOUVEAU champ racine
    // ... reste inchange ...
}
```

Dans `build`, apres la construction de `meta` :

```rust
let company = crate::models::company_profile::derive(assessment, current_year);
```

`ReportMeta.naf_label` et `ReportMeta.size_label` restent alimentes comme aujourd'hui pour ne rien casser, mais deviennent redondants avec `CompanyProfile`. Decision : on garde `ReportMeta` tel quel en V1 (zero regression) et le Typst lit desormais `data.company` pour le bloc d'identification enrichi. Une consolidation ulterieure de `ReportMeta` dans `CompanyProfile` est possible mais hors scope ici pour limiter la surface de changement et le risque sur les tests stables.

Pas de schema SQL, pas de migration : l'enrichment est deja persiste, on ne touche ni a la table ni a `enrich.rs`.

## API surface

Aucune route HTTP nouvelle.

| Element | Signature | Description |
|---|---|---|
| `company_profile::derive` | `fn derive(assessment: &Assessment, current_year: u16) -> CompanyProfile` | Derive les faits entreprise. Pure, partagee report + questionnaire. |
| `company_profile::CompanyProfile` | struct serialisable | Faits consolides, consommes par `cover.typ` (10) et la vue web (09). |
| `ReportData.company` | `CompanyProfile` | Champ racine serialise, lu par le template de couverture. |

Les helpers `naf_label` et `size_label` actuellement prives dans `data.rs` doivent etre reutilises par `company_profile`. Decision : les deplacer dans `company_profile` (ou un sous-module partage) et les exposer en `pub(crate)`, puis `data.rs` les reimporte. Cela evite la duplication de la nomenclature NAF. `today_fr` reste dans `data.rs` (specifique au rapport).

## Flux principal

```
Generation PDF (deja existant)
  -> ReportData::build(config, assessment, score, recs, medians)
       -> current_year = chrono::Utc::now().year()
       -> company_profile::derive(assessment, current_year)   [NOUVEAU]
            company_name / siren            <- colonnes (obligatoires)
            naf_label / size_label          <- colonne, repli enrichment
            created_year / address          <- enrichment (sirene puis company)
            age_years                       <- current_year - created_year (borne)
            age_context                     <- libelle court si age present
            -> CompanyProfile
       -> data.company = CompanyProfile
  -> serde_json::to_string(&data)  (champ company inclus)
  -> LunatechWorld::with_inputs(json)
  -> cover.typ : bloc d'identification enrichi via data.company    [NOUVEAU]
       field("SIREN", ...) field("Secteur", ...) field("Effectif", ...)
       if age present : field("Anciennete", ...) ou contexte court
       if address present : field("Siege", ...)
       field("Date de l'audit", ...)
  -> PDF (8 a 12 pages)
```

## Mise en page de la couverture

On enrichit la couverture existante via le helper `field(label, value)` deja present dans `cover.typ`, plutot que de creer une section dediee. Justification : les faits entreprise ont leur place naturelle sur la couverture (identification immediate, user story 3), le helper `field` gere deja le pattern label gris / valeur claire, et un bloc separe ailleurs dans le document creerait un doublon visuel avec la couverture.

Ordre propose des `field` sur la couverture :

```
SIREN
Secteur          (si naf_label)
Effectif         (si size_label)
Anciennete       (si age_years : "X ans, creee en AAAA" ou contexte court)
Siege            (si address)
Date de l'audit
```

Le Typst lit `data.company.*` et garde les gardes `if ... != none` deja en place pour le secteur et l'effectif. Aucune couleur en dur : on reutilise `caption-text`, `text-light`, `size-body` du theme. Aucun em dash, aucun emoji. Bilingue : la couverture est aujourd'hui en FR code en dur comme toutes les sections ; on reste aligne, sans introduire de bilinguisme partiel sur la seule couverture (meme posture que le plan 06).

Impact pagination : la couverture gagne deux a trois lignes (anciennete, siege). Un siege peut etre long (adresse complete). Mitigation : afficher l'adresse sur une ligne, et si le risque de debordement apparait, abreger (ville + code postal) plutot que l'adresse complete. Decision de forme retenue pour les questions ouvertes de la spec : age affiche comme nombre d'annees avec rappel de l'annee de creation, adresse affichee en forme compacte si elle est longue. La couverture n'ajoute aucune page : impact pagination quasi nul, a confirmer en test.

## Erreurs

Aucune variante nouvelle dans `AppError`. `company_profile::derive` est infaillible par conception : elle retourne toujours un `CompanyProfile` valide (company_name et siren toujours presents, le reste en `Option`). Pas de `Result`, donc pas de `?`. C'est la traduction directe de la degradation gracieuse.

## Coordination avec specs voisines

La spec 06 (provenance des donnees) a deja un plan (`specs/06-rapport-provenance-donnees/plan.md`) qui fait AUSSI lire `enrichment` par `ReportData::build`, ajoute un champ racine `data_sources` et une section Typst, et touche le meme test `serialisation_typst_champs_stables` ainsi que la meme pagination. Points de coordination :

a) **Ordre d'implementation.** Implementer la spec 10 AVANT la spec 06. La spec 10 introduit la premiere lecture de l'enrichment dans `data.rs` et pose la convention de lecture defensive (priorite colonne puis repli, `Value::get` / `as_str`, jamais de unwrap). La spec 06 s'appuiera sur cet acces deja en place.

b) **Qui lit l'enrichment dans `data.rs`.** La spec 10 etablit le pattern : `build` lit l'enrichment via le module pur `company_profile`. La spec 06 ajoute son propre module pur `provenance` et son champ `data_sources`. Les deux modules lisent le meme blob mais pour des finalites disjointes (10 = faits entreprise, 06 = etat des sources). Aucun des deux ne mute le blob ni `enrich.rs`. `build` appellera les deux derivations en sequence.

c) **Eviter la redondance de contenu.** L'annee de creation et le secteur affiches par le bloc entreprise de la spec 10 (sur la couverture) ne doivent PAS etre repetes mot pour mot par le resume de provenance de la spec 06. Le resume INSEE Sirene de 06 ("Secteur et tranche d'effectif identifies, entreprise creee en AAAA") restitue QUE la source a contribue, pas le fait lui-meme deja affiche en couverture. Recommandation pour 06 : ajuster le resume Sirene pour ne pas redire le secteur ni l'annee en clair, et se concentrer sur le constat de provenance (par exemple "Donnees structurelles obtenues" sans recopier les valeurs). A trancher en revue de 06 une fois 10 livree.

d) **Pagination conjointe.** La spec 10 ajoute des lignes a la couverture (impact faible) ; la spec 06 ajoute une section entiere (impact fort sur la borne 12 pages). La validation de pagination 8 a 12 pages doit etre refaite avec 06 ET 10 ensemble une fois les deux livrees, pas seulement isolement. Le test `rapport_riche_ne_depasse_pas_douze_pages` doit etre execute sur le cumul des deux features.

Avec la spec 09 (questionnaire) : partage du module `company_profile` decrit plus haut. La spec 10 livre le module ; 09 le consomme et l'etend pour ses besoins web sans modifier le contrat utilise par le rapport.

## Strategie de tests

### Unit (dans `src/models/company_profile.rs`)

- Priorite colonne : `naf_code` / `size_bucket` presents en colonne ET en enrichment avec des valeurs differentes ; le profil retient la colonne (verrouille AC 3 dans le bon sens, colonne prime).
- Repli enrichment : colonne `naf_code` / `size_bucket` absente mais presente dans `enrichment.sirene` ; le profil utilise le repli (AC 3).
- Repli en cascade : valeur absente de `enrichment.sirene` mais presente dans `enrichment.company` ; le profil descend au second repli.
- Omission : champ absent en colonne ET dans enrichment ; le champ correspondant est `None` (AC 4).
- created_year et age : annee presente, `current_year` connu ; `age_years` correct et `age_context` non vide.
- Age aberrant : annee de creation dans le futur ; `age_years` et `age_context` valent `None`, pas d'age negatif.
- Types inattendus sans panic : `enrichment.sirene = "texte"`, `enrichment.company.created_year = "abc"`, `enrichment = 42` ; aucune panique, champs en repli ou `None`.
- Enrichment vide (`{}`) et colonnes None : seuls company_name et siren remplis, tout le reste `None`.
- Aucun texte genere (libelles, age_context) ne contient d'em dash ni d'emoji (meme garde que les tests existants de `data.rs`).

### Integration (dans `src/report/data.rs` et `src/report/typst_env.rs`)

- Etendre `serialisation_typst_champs_stables` : ajouter `"company"` a la liste des champs racine verrouilles (contrat avec le template). Modification attendue, pas une regression.
- Verifier que `company` expose `company_name`, `siren`, et que `naf_label` / `size_label` / `created_year` / `age_years` / `address` sont presents (en `Option`).
- Cas repli de bout en bout : un `Assessment` avec colonnes `naf_code` / `size_bucket` a `None` mais enrichment riche ; apres `build`, `data.company.naf_label` et `data.company.size_label` sont `Some` (preuve que le rapport beneficie du repli, contrairement a `ReportMeta` qui omettait).
- Compilation Typst : `rapport_complet`, `rapport_riche_ne_depasse_pas_douze_pages`, `rapport_partiel_sans_use_case_compile` continuent de passer, bornes 8 a 12 pages tenues avec la couverture enrichie.
- Presence dans le texte rendu : l'adresse et la mention d'anciennete apparaissent sur la couverture d'un rapport dont l'enrichment les contient.
- `templates_report_sans_em_dash` : la couverture modifiee reste sans em dash (le test couvre deja `cover.typ` ; verifier qu'il reste vert).

### End to end (manuel, cargo run)

- Generer le PDF de l'audit de demonstration (seed) et verifier visuellement la couverture : secteur, effectif, anciennete et siege lisibles, theme luxe sombre et or respecte, pas de debordement, aucune regression sur les sections existantes ni sur la page de resultats (AC 9).
- Verifier un cas a enrichment partiel : seuls les champs disponibles apparaissent, aucun champ vide ni placeholder.

## Migration et compatibilite

- `ReportData` gagne un champ `company` rempli en interne par `build` ; aucun autre point de construction n'existe, donc aucun appelant a modifier.
- `ReportMeta` reste inchange : zero impact sur les sections existantes qui le consomment.
- `enrichment` etait jusqu'ici ignore par le rapport : on commence a le lire (comme prevu par la spec), sans modifier sa production dans `enrich.rs` ni son schema. Aucun impact sur la collecte ni sur la base.
- Les helpers `naf_label` / `size_label` migrent de `data.rs` vers `company_profile` en `pub(crate)` ; `data.rs` les reimporte. Refactor interne sans changement de comportement, les tests existants de libelles restent valables.
- Aucun impact sur le scoring (la feature est purement descriptive, hors scope confirme par la spec).
- Le seed de demonstration : son `enrichment` est restitue tel quel ; s'il est vide ou partiel, la couverture se degrade proprement.

## Estimation

- Taille : environ 150 a 200 lignes de Rust (dont environ la moitie de tests dans `company_profile.rs`), plus environ 15 a 20 lignes de Typst dans `cover.typ`, plus environ 10 lignes de cablage (champ et appel dans `data.rs`, re-export dans `models/mod.rs`).
- Effort : environ 3 a 5 heures cumulees, dont une part sur la migration des helpers de libelles et la verification de pagination de la couverture.
- Nombre de taches estimees : environ 5 (module et struct, derivation et repli defensif, age et contexte, cablage data.rs et migration des helpers, couverture Typst et tests).

## Suite

Pour decomposer en taches, lancer `/tasks` dans Claude Code.
