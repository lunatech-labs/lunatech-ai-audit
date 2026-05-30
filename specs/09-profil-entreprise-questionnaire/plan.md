# Plan : Profil entreprise a l'etape de confirmation du questionnaire

**Spec** : `specs/09-profil-entreprise-questionnaire/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-30

## Resume des decisions

L'etape de confirmation (`step == 1` dans le code) gagne un encart profil entreprise et un pre-remplissage de la question de taille, alimentes uniquement par le blob `enrichment` deja persiste. Aucun nouvel appel reseau. On reutilise tel quel `crate::models::company_profile::derive` (livre par la spec 10) pour les faits communs, on ne le modifie pas, et on lit les rares signaux specifiques au questionnaire (GitHub, site web) dans un petit type dedie cote `routes`. Le pre-remplissage repose sur une table de correspondance pure entre tranche d'effectif et option du formulaire, avec degradation gracieuse stricte.

## Architecture

Trois zones touchees, aucune nouvelle dependance, aucun nouveau module sous `models`.

```
src/
├── models/
│   └── company_profile.rs   (REUTILISE tel quel, non modifie : derive() + CompanyProfile)
└── routes/
    └── questionnaire.rs      (modifie : show_step derive le profil + signaux + taille pre-remplie)

templates/
└── questionnaire.html        (modifie : encart profil + attribut selected sur la question de taille)
```

Decisions d'architecture, point par point.

### 1. Reutilisation de `company_profile` (decision tranchee : reutiliser, ne rien creer)

`show_step` lit aujourd'hui seulement `company_name` par une requete ciblee. On remplace cette requete par `Assessment::load(&state.db, &id)` (deja en place dans `src/models/assessment.rs`), qui charge l'objet complet, blob `enrichment` compris, sans appel reseau. On appelle ensuite `crate::models::company_profile::derive(&assessment, current_year)` et on passe le `CompanyProfile` resultant au template, mais seulement pour l'etape de confirmation.

Justification du choix de `Assessment::load` plutot qu'une seconde requete SQL artisanale : le loader existe, il est teste, il deserialise deja le blob `enrichment` defensivement (`unwrap_or_else(json!({}))`), et `derive` attend precisement un `&Assessment`. Ecrire une requete partielle obligerait a reconstruire un `Assessment` a la main, ce qui dupliquerait la logique de chargement pour aucun gain. Le cout est une lecture de colonnes en plus sur une requete deja indexee par cle primaire, negligeable.

Exposition au template : le champ profil est **optionnel** sur la struct du template et ne porte une valeur qu'a l'etape de confirmation. Aux etapes 2 et 3, il vaut `None` et le template ne rend pas l'encart. Cela evite de deriver un profil inutilement sur des etapes qui n'en ont pas besoin, et garde le rendu de l'encart strictement borne a la confirmation.

`current_year` est obtenu via `chrono` comme ailleurs dans le projet (le rapport derive deja l'annee courante de cette facon). On extrait l'annee une seule fois en debut de handler. `derive` reste pur et deterministe puisque l'annee lui est injectee.

### 2. Signaux complementaires GitHub et site web (decision tranchee : NE PAS polluer `CompanyProfile`)

La spec veut mentionner, si disponibles, la presence d'une organisation GitHub publique et un site web detecte. `CompanyProfile` ne porte pas ces champs, par decision de la spec 10 : c'est un contrat partage avec le rapport, borne aux faits entreprise communs (raison sociale, SIREN, secteur, taille, age, adresse).

Decision : on ne touche pas a `CompanyProfile`. Les deux signaux specifiques au questionnaire sont lus localement dans `routes/questionnaire.rs`, depuis le blob `enrichment` deja charge, vers un petit type dedie `QuestionnaireSignals` defini dans ce meme fichier de routes.

Justification :

- **Separation des contrats.** `CompanyProfile` sert deux surfaces (rapport et questionnaire). Y ajouter des champs utiles a une seule surface gonfle un type partage et risque de fuiter dans le rapport des champs non voulus. La spec 10 a explicitement borne ce type.
- **Localite de la donnee.** Ces signaux ne servent que l'encart de confirmation. Un type local aux routes exprime exactement ce perimetre, sans creer un module sous `models` pour deux booleens et deux options.
- **Pas de sur-conception.** Une struct simple avec une fonction de lecture defensive suffit. Pas de trait, pas de generique.

Lecture defensive du blob, en miroir de ce que fait deja `company_profile::derive` : `Value::get` puis `as_str` / `as_bool`, jamais de `from_value` sur la struct complete, jamais de `unwrap`. Cle absente, `null` ou type inattendu retombe en `None` ou `false`, sans panic.

Cles JSON exactes confirmees dans le code source des modules d'enrichissement (snake_case, aucun rename serde) :

- `enrichment.github.org_login` : `Option<String>`. Presence d'une organisation GitHub publique. On expose le login si present et non vide.
- `enrichment.website.url` : `Option<String>`. Site web detecte. On expose l'URL si presente et non vide.

On se limite a ces deux signaux factuels et verifies, conformement a la mitigation de risque de la spec (constats factuels en lecture seule, champs fiables). On n'expose ni langages, ni compteurs de repos, ni tech detectee a cette etape : ce sont des signaux de scoring, pas des faits a confirmer par l'utilisateur.

### 3. Pre-remplissage de la taille (table de correspondance)

La question porte le champ `q1_size` avec ces options codees en dur dans le template : `<10`, `10-49`, `50-249`, `250-999`, `1000-4999`, `5000+`.

La source de la taille est la meme cascade que `company_profile` : colonne `assessment.size_bucket` en priorite, puis `enrichment.sirene.size_bucket`, puis `enrichment.company.size_bucket`. On ne recalcule pas cette cascade a la main : on reutilise la valeur deja resolue. `CompanyProfile.size_label` est un libelle lisible, pas le code, donc inutilisable pour le `selected`. On extrait donc le `size_bucket` brut via la meme cascade, dans une fonction locale au handler, et on en derive l'option du formulaire par une table de correspondance pure.

Table de correspondance entre les codes de tranche simplifies INSEE (ceux que `company_profile::size_label` connait deja : TPE, PE, ME, ETI, GE) et les options du formulaire :

| Code tranche INSEE | Libelle | Option `q1_size` cible |
|---|---|---|
| TPE | Tres petite entreprise (< 10) | `<10` |
| PE | Petite entreprise (10 a 49) | `10-49` |
| ME | Moyenne entreprise (50 a 249) | `50-249` |
| ETI | Entreprise de taille intermediaire (250 a 4999) | `250-999` |
| GE | Grande entreprise (5000+) | `5000+` |
| (autre ou absent) | inconnu | aucune (pas de `selected`) |

Note sur ETI et les paliers fins. La definition INSEE de l'ETI couvre 250 a 4999 salaries, qui chevauche deux options du formulaire (`250-999` et `1000-4999`). En l'absence d'effectif precis dans le code de tranche simplifie, on ne peut pas trancher entre ces deux paliers. On retient `250-999` comme defaut conservateur pour une ETI, et on documente ce choix dans un commentaire citant l'INSEE. L'utilisateur garde la main pour corriger vers `1000-4999`. Le pre-remplissage est une aide, pas un verrou (acceptance criteria 3).

Strategie de selection cote template : le handler passe au template une valeur `prefilled_size: Option<String>` qui contient l'option cible (par exemple `Some("50-249")`) ou `None`. Le template ajoute l'attribut `selected` sur l'option dont la `value` egale `prefilled_size`. Si `prefilled_size` vaut `None`, l'option vide `Selectionner` reste selectionnee par defaut et la question est utilisable normalement (acceptance criteria 5).

La fonction de correspondance est pure (`fn size_bucket_to_option(bucket: &str) -> Option<&'static str>`), sans I/O, donc directement testable in-crate.

### 4. Source de verite de la taille et compatibilite a la soumission

Source de verite unique : meme priorite que `company_profile`, colonne `size_bucket` d'abord, blob `enrichment` en repli. Cela garantit la coherence entre l'encart (qui affiche `size_label` via `derive`) et l'option pre-selectionnee (qui derive du meme `size_bucket` via la table). Les deux lisent la meme cascade, donc ne peuvent pas diverger.

Comportement a la soumission (`submit_step`) : aucune modification du handler de soumission. La question `q1_size` reste un `<select>` dont la valeur soumise est l'une des chaines d'option (`<10`, `10-49`, ...), exactement comme aujourd'hui. Que l'utilisateur garde la valeur pre-remplie ou la corrige, le navigateur soumet la meme forme de valeur.

Non regression du typage (spec 05). `parse_answers` coerce en entier seulement une occurrence unique dont la valeur parse integralement en `i64`. Les valeurs de `q1_size` (`<10`, `10-49`, `5000+`, ...) ne parsent jamais en `i64` (caracteres non numeriques), donc restent des chaines, exactement comme avant cette spec. Le pre-remplissage ne change pas la valeur emise, seulement l'option selectionnee par defaut. Il n'y a donc aucun chemin par lequel le typage des reponses ou le scoring puissent regresser. Un test de non regression verrouille ce point.

### 5. Mise en page de l'encart

Placement : dans `templates/questionnaire.html`, a l'interieur du bloc `{% if step == 1 %}`, au dessus des questions, juste apres le titre de confirmation. Il restitue ce que Lunatech a trouve avant que l'utilisateur ne reponde, ce qui sert l'intention produit (confiance, confirmation en un coup d'oeil).

Style : sobre, conforme au design system Editorial ivoire et bordeaux. Carte ou panneau pose sur le fond papier, separe par un filet bordeaux fin, interieur aere. Les libelles de champ en gris legende, les valeurs en encre. Les deux signaux secondaires (GitHub, site web) en mention discrete, sous les faits principaux, sans alourdir l'encart. Pas de couleur portant seule l'information. Pas d'em dash, pas d'emoji.

Indicateur de pre-remplissage automatique (question ouverte de la spec). Decision : pas d'indicateur visuel distinct par champ. L'encart lui meme, introduit par une phrase courte du type "Informations trouvees a partir des sources publiques", signale globalement la provenance. Ajouter un marqueur par champ alourdirait l'encart sans valeur claire et irait contre la sobriete du design system. La phrase d'introduction de l'etape ("Nous avons pre-rempli certains champs... Ajustez si besoin") deja presente couvre le besoin pour la question de taille.

Degradation gracieuse stricte (acceptance criteria 4) : chaque champ du `CompanyProfile` est optionnel sauf `company_name` et `siren` (colonnes obligatoires). Le template teste chaque `Option` et n'affiche que les champs presents, sans bloc vide, sans valeur factice, sans message d'erreur. Si l'enrichissement a totalement echoue, l'encart se reduit aux seuls `company_name` et `siren`, qui sont toujours connus. L'encart ne disparait jamais completement puisque ces deux faits existent toujours, ce qui est coherent avec l'intention (au minimum, l'utilisateur voit quelle entreprise est auditee).

Bilinguisme : francais par defaut, anglais supporte, conformement a la convention du projet. Les libelles de l'encart suivent le meme mecanisme bilingue que le reste du questionnaire (le template actuel est en francais ; l'anglais est gere par la couche d'internationalisation du projet, hors perimetre de cette spec qui se contente de respecter le pattern en place).

## Modele de donnees

Aucune migration, aucune nouvelle table, aucune colonne. La donnee provient exclusivement du blob `enrichment` deja persiste.

`CompanyProfile` est reutilise tel quel depuis `src/models/company_profile.rs`, non modifie. Rappel de sa surface (deja livree) : `company_name`, `siren`, `naf_label`, `size_label`, `created_year`, `age_years`, `age_context`, `address`.

Nouveau type local a `src/routes/questionnaire.rs`, signaux specifiques au questionnaire :

```rust
/// Signaux secondaires propres a l'encart de confirmation, lus depuis le blob
/// enrichment. Volontairement hors de CompanyProfile (contrat partage avec le
/// rapport). Faits en lecture seule, jamais d'I/O.
struct QuestionnaireSignals {
    /// Login d'une organisation GitHub publique, None si absent.
    github_org: Option<String>,
    /// URL d'un site web detecte, None si absent.
    website_url: Option<String>,
}

/// Lecture defensive : cle absente, null ou type inattendu retombe en None.
fn read_signals(enrichment: &serde_json::Value) -> QuestionnaireSignals { /* ... */ }
```

Struct du template (modification de `StepTemplate`), profil et signaux optionnels, taille pre-remplie optionnelle :

```rust
#[derive(Template)]
#[template(path = "questionnaire.html")]
pub struct StepTemplate {
    pub audit_id: String,
    pub step: u8,
    pub total_steps: u8,
    pub progress_pct: u8,
    pub company_name: String,
    pub primary_color: String,
    // Renseignes seulement a l'etape de confirmation (step == 1), sinon None.
    pub profile: Option<CompanyProfile>,
    pub github_org: Option<String>,
    pub website_url: Option<String>,
    pub prefilled_size: Option<String>,
}
```

Table de correspondance taille, fonction pure locale :

```rust
/// Convertit un code de tranche d'effectif INSEE simplifie en l'option de la
/// question de taille du formulaire. None si inconnu ou absent (graceful
/// degradation : aucune option pre-selectionnee).
fn size_bucket_to_option(bucket: &str) -> Option<&'static str> { /* table section 3 */ }
```

## API surface

Aucun nouvel endpoint, aucune nouvelle fonction publique. Les routes existantes sont conservees.

| Methode | Path | Description |
|---|---|---|
| GET | /audit/:id/step/:n | Inchangee en signature. A l'etape de confirmation, rend en plus l'encart profil et pre-remplit la taille. |
| POST | /audit/:id/step/:n | Inchangee. Aucune modification du parsing ni du merge des reponses. |

## Flux principal

```
Utilisateur -> GET /audit/:id/step/1
                  |
                  v
        show_step (routes/questionnaire.rs)
                  |
                  | Assessment::load(db, id)         (lecture SQLite, AUCUN appel reseau)
                  v
        +-----------------------------+
        | si n == 1 (confirmation) :  |
        |  current_year via chrono    |
        |  company_profile::derive()  | -> CompanyProfile (faits communs)
        |  read_signals(enrichment)   | -> github_org, website_url
        |  size_bucket cascade        |
        |  size_bucket_to_option()    | -> prefilled_size
        +-----------------------------+
                  |
                  v
        StepTemplate { profile, github_org, website_url, prefilled_size, ... }
                  |
                  v
        questionnaire.html
          - encart profil (champs presents seulement)
          - q1_size avec option selected = prefilled_size
                  |
                  v
        Utilisateur ajuste si besoin -> POST /audit/:id/step/1
                  |
                  v
        submit_step (INCHANGE) -> parse_answers -> merge answers -> step 2
```

## Erreurs

Aucune nouvelle variante de `AppError`. `Assessment::load` renvoie deja une erreur mappee sur audit introuvable, comme la requete actuelle de `show_step` (qui mappe l'echec SQL sur `AppError::NotFound`). On conserve ce comportement : un identifiant inconnu donne `NotFound`. La lecture du blob et la derivation du profil ne produisent jamais d'erreur (lecture defensive, retombe en `None`), conformement a la degradation gracieuse.

## Strategie de tests

Le crate etant un binaire, tous les tests sont in-crate (`#[cfg(test)]` dans le module concerne), dans le style des tests deja presents dans `questionnaire.rs` et `company_profile.rs`.

- **Unit, table de correspondance taille** (`size_bucket_to_option`) :
  - chaque code connu (TPE, PE, ME, ETI, GE) mappe vers l'option attendue, ETI vers `250-999` avec assertion documentant le choix conservateur ;
  - code inconnu et chaine vide retombent sur `None` ;
  - fonction pure, aucune fixture DB requise.
- **Unit, lecture des signaux** (`read_signals`) :
  - `github.org_login` et `website.url` presents et non vides sont exposes ;
  - cles absentes, `null`, chaines vides, types inattendus, blob scalaire : retombent sur `None` sans panic.
- **Unit, derivation du profil au handler** : verifier qu'a l'etape de confirmation, le `CompanyProfile` est bien derive depuis l'`Assessment` et passe au template. Selon la testabilite du handler Axum, soit on teste une fonction d'assemblage extraite (recommande : isoler la construction du `StepTemplate` a partir d'un `&Assessment` et de `current_year` dans une fonction pure testable sans `State`), soit on couvre via un test d'integration sur le routeur. Recommandation : extraire `fn build_confirm_template(assessment, current_year, primary_color) -> StepTemplate` pour un test unitaire direct et deterministe.
- **Unit, cas degrade** : un `Assessment` au blob `enrichment` vide produit un template ou `profile` ne porte que `company_name` et `siren`, le reste a `None`, `github_org` et `website_url` a `None`, `prefilled_size` a `None`. L'etape reste construisible (acceptance criteria 4 et 5).
- **Unit, pre-remplissage absent** : taille absente partout -> `prefilled_size == None`, aucune option pre-selectionnee.
- **Non regression soumission et scoring (spec 05)** : conserver et ne pas casser les tests existants de `parse_answers` et le test de pont vers le scoring. Ajouter un test verrouillant que `q1_size` reste type chaine apres `parse_answers` (par exemple `q1_size=50-249` et `q1_size=<10`), pour prouver que le pre-remplissage n'introduit aucune coercition numerique.
- **End to end (manuel ou cargo run)** : sur l'audit de demonstration et sur un audit reel, verifier visuellement que l'encart s'affiche a l'etape de confirmation, que la taille est pre-selectionnee quand connue, que la soumission passe a l'etape suivante sans erreur (acceptance criteria 9, incluant la demo).

## Migration et compatibilite

- Aucune migration SQL, aucune colonne, aucune table.
- `src/models/company_profile.rs` : non modifie, reutilise tel quel.
- `src/routes/questionnaire.rs` : `show_step` remplace sa requete partielle par `Assessment::load`, derive le profil et les signaux a l'etape de confirmation, calcule `prefilled_size`. `submit_step` et `parse_answers` ne changent pas.
- `templates/questionnaire.html` : ajout de l'encart sous le titre de l'etape de confirmation et de l'attribut `selected` pilote par `prefilled_size` sur les options de `q1_size`. Le reste du template est inchange.
- Compatibilite ascendante totale : un audit existant dont le blob est partiel ou vide affiche l'etape sans casse, par degradation gracieuse.

## Estimation

- Taille : ~90 lignes de Rust (handler retravaille, `read_signals`, `size_bucket_to_option`, fonction d'assemblage extraite) plus ~120 lignes de Rust de tests, plus ~40 lignes de template HTML pour l'encart et le `selected`.
- Effort : ~4 a 6 heures cumulees, tests inclus.
- Nombre de taches estimees : ~6 (assemblage handler, lecture signaux, table taille, encart template, selected template, tests et non regression).

## Suite

Pour decomposer en taches, lancer `/tasks` dans Claude Code.
