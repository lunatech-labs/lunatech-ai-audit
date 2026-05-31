# Plan : Désambiguïsation d'entreprise à la recherche par nom

**Spec** : `specs/12-desambiguisation-entreprise/spec.md`
**Auteur** : rust-architect
**Date** : 2026-05-31

## Synthèse de la décision

L'API Recherche d'Entreprises ne donne pas la liste exhaustive des établissements
en un appel, et n'a pas d'endpoint par identifiant. Tout passe par `GET /search?q=`.
On en tire trois conséquences structurantes, tranchées plus bas :

1. La détection d'entrée (SIREN 9 chiffres, SIRET 14 chiffres, sinon nom) est une
   fonction pure isolée et testable, sans I/O.
2. La sélection d'entité tient en un seul appel `/search?q=<nom>&per_page=12` :
   tous les champs d'affichage sont dans `results[]`.
3. La sélection d'établissement est volontairement limitée et dégradée. On offre
   le choix uniquement quand `nombre_etablissements_ouverts > 1`, et la liste
   affichable se réduit au `siege` plus les `matching_etablissements` actifs.
   On assume ne pas lister exhaustivement les grandes entités (hors scope spec).

On reste sur HTML server-side classique (formulaires POST + GET, redirections),
sans JavaScript spécifique. HTMX reste disponible mais n'est pas requis ici :
le flux est une suite de pages, pas une interaction partielle. Aucun nouveau crate.

## Architecture

On crée un module de désambiguïsation pur sous `enrichment`, on étend le client
`recherche_entreprises`, on ajoute des routes et leurs handlers, et trois nouveaux
templates. La création effective de l'audit (le bloc `tokio::join!` plus l'INSERT)
est extraite de `start_audit` vers une fonction réutilisable, appelée depuis le
chemin direct comme depuis les pages de sélection. Aucune régression sur le SIREN
direct (AC 13) car ce chemin appelle exactement la même fonction d'identification
puis de création qu'aujourd'hui.

```
src/
├── enrichment/
│   ├── mod.rs                      (modifié : expose le sous-module input)
│   ├── input.rs                    (NOUVEAU : détection d'entrée, fonction pure)
│   └── recherche_entreprises.rs    (modifié : search_entities, search_establishments,
│                                     resolve_one, parsing étendu, structs publiques)
├── routes/
│   ├── mod.rs                      (modifié : nouvelles routes)
│   └── enrich.rs                   (modifié : start_audit dispatche selon l'entrée ;
│                                     create_audit extrait ; handlers de sélection)
└── models/
    └── company.rs                  (modifié : Company gagne un établissement de
                                     contexte optionnel, sérialisé dans enrichment)

templates/
├── home.html                       (modifié : placeholder et libellé, pas de logique)
├── select_entity.html              (NOUVEAU : page de sélection d'entité)
├── select_establishment.html       (NOUVEAU : page de sélection d'établissement)
└── partials/
    └── search_empty.html           (NOUVEAU, optionnel : bloc "aucun résultat")
```

Découpage des responsabilités :

```
enrichment::input          -> classifie la saisie (pur, sans I/O)
recherche_entreprises      -> appels API + parsing (I/O, async, timeout)
routes::enrich             -> orchestration, état entre pages, rendu HTML
models::company            -> structures de données partagées et persistées
```

## Modèle de données

### Détection d'entrée (pur, sans I/O)

```rust
// src/enrichment/input.rs

/// Nature de la saisie utilisateur, déterminée sans aucun appel réseau.
pub enum QueryKind {
    Siren(String),  // 9 chiffres exactement
    Siret(String),  // 14 chiffres exactement
    Name(String),   // tout le reste, terme de recherche plein texte
}

/// Classe une saisie déjà `trim()`. Ne garde que les chiffres pour tester
/// SIREN/SIRET afin de tolérer les séparants saisis par l'utilisateur
/// (espaces, points). Un texte non purement numérique reste un nom.
pub fn classify(input: &str) -> QueryKind;
```

Règle retenue, conforme aux AC 1, 2, 3 :
- On retire espaces et séparateurs courants, puis on regarde si le reste est
  purement numérique.
- Numérique de longueur 9 -> `Siren`.
- Numérique de longueur 14 -> `Siret`.
- Tout le reste (y compris un numérique de longueur 10, 12, etc., qui n'est ni
  un SIREN ni un SIRET valide) -> `Name`, donc recherche par nom. C'est le choix
  le plus sûr : on ne devine pas, on laisse l'utilisateur désambiguïser.

### Structures de résultat API (dans `recherche_entreprises`)

On étend la désérialisation. Tous les champs nouveaux sont `Option` (diffusion
partielle INSEE, mode minimal, absences fréquentes documentées dans la recherche
API). On expose des structures publiques propres, distinctes des structs serde
internes, pour que les handlers et templates ne dépendent pas du format brut API.

```rust
// Vue d'affichage d'une entité candidate (page de sélection d'entité).
pub struct EntityChoice {
    pub siren: String,
    pub display_name: String,         // nom_complet sinon nom_raison_sociale sinon SIREN
    pub naf_label: Option<String>,    // résolu via company_profile::naf_label
    pub siege_address: Option<String>,
    pub open_establishments: Option<u32>, // nombre_etablissements_ouverts (indice de taille)
    pub is_active: bool,              // etat_administratif == "A"
}

// Résultat d'une recherche par nom, avec info de troncature (AC 8).
pub struct EntitySearch {
    pub entities: Vec<EntityChoice>,
    pub total_results: u32,           // tel que renvoyé par l'API (plafonné 10000)
    pub truncated: bool,              // total_results > entities.len()
}

// Vue d'affichage d'un établissement (page de sélection d'établissement).
pub struct EstablishmentChoice {
    pub siret: String,
    pub address: Option<String>,
    pub postal_code: Option<String>,
    pub city: Option<String>,         // libelle_commune
    pub is_siege: bool,
}
```

### Company : établissement de contexte

Décision sur la question ouverte de la spec (faut-il persister l'établissement) :
**oui, mais sans migration et sans changer le niveau d'évaluation au SIREN.**

L'audit reste indexé et scoré au SIREN (colonne `siren` inchangée). On ajoute
l'établissement de contexte (SIRET et adresse) à la structure `Company`, qui est
déjà sérialisée dans le blob `enrichment` (clé `company`). Aucune colonne nouvelle,
aucune migration : le JSON `enrichment` existant l'absorbe. `company_profile::derive`
lit déjà l'adresse depuis `enrichment.company.address` ; on garde ce chemin, et
l'adresse de contexte choisie devient simplement la valeur de `company.address`.

```rust
// src/models/company.rs (champs ajoutés, tous optionnels)
pub struct Company {
    // ... champs existants inchangés ...
    /// SIRET de l'établissement de contexte choisi ou déduit. None si seul le
    /// siège est connu et qu'aucun choix n'a été fait.
    pub context_siret: Option<String>,
    /// true si l'établissement de contexte est le siège (cas par défaut).
    pub context_is_siege: Option<bool>,
}
```

`address` continue de porter l'adresse de contexte (siège par défaut, ou
établissement choisi). Ainsi le rapport PDF et la page résultats affichent
automatiquement la bonne adresse via `company_profile::derive`, sans autre
modification. Aucune migration SQL nécessaire.

## API surface

### Routes HTTP ajoutées

| Méthode | Path | Description |
|---|---|---|
| POST | /audit | Inchangé en signature. Dispatche : SIREN/SIRET direct -> crée l'audit et redirige (comportement actuel) ; nom -> affiche la page de sélection d'entité, ou enchaîne si une seule entité. |
| GET | /audit/select-entity | Affiche les entités candidates pour un nom. Porte le terme via query param `q`. Re-requête l'API (état non bufferisé côté serveur). |
| POST | /audit/select-entity | Reçoit le SIREN choisi, résout l'entité, puis branche vers la sélection d'établissement ou crée l'audit directement. |
| POST | /audit/select-establishment | Reçoit le SIRET de contexte choisi (ou "siège"), crée l'audit et redirige vers /audit/:id/step/1. |

Note sur GET vs POST de sélection d'entité : la liste est obtenue par un GET
`select-entity?q=<terme>` (idempotent, rechargeable, partageable, bouton retour
sain). Le choix d'une entité est un POST car il déclenche une résolution puis
potentiellement la création de l'audit. Pour le chemin "nom", `POST /audit`
redirige (303 See Other) vers `GET /audit/select-entity?q=<terme>` quand il y a
plusieurs résultats. Cela évite de re-soumettre le formulaire au rafraîchissement.

### Fonctions publiques (recherche_entreprises)

```rust
// Résout une entité unique à partir d'un SIREN ou SIRET (chemin direct).
// Pour un SIRET, fixe aussi l'établissement de contexte sur ce SIRET.
pub async fn resolve_one(http, config, kind: &QueryKind) -> AppResult<Company>;

// Recherche par nom, jusqu'à `per_page` (12) entités, avec info de troncature.
pub async fn search_entities(http, config, name: &str) -> AppResult<EntitySearch>;

// Liste les établissements actifs affichables d'une entité : siège plus
// matching_etablissements actifs. Re-requête par nom_complet pour peupler
// matching quand on part d'un SIREN. Dégradation gracieuse sur le siège seul.
pub async fn search_establishments(http, config, siren, name) -> AppResult<Vec<EstablishmentChoice>>;
```

La fonction `find` actuelle est conservée comme alias mince au-dessus de
`resolve_one` le temps de la migration, ou remplacée directement par les appels
de `start_audit` (à trancher en phase tasks ; remplacement net préféré).

### Fonction d'orchestration extraite (enrich.rs)

```rust
// Extrait du start_audit actuel : tokio::join! des enrichissements + INSERT.
// Réutilisée par tous les chemins (SIREN direct, SIRET direct, entité choisie,
// établissement choisi) pour garantir l'absence de régression (AC 13).
async fn create_audit(state: &AppState, company: Company) -> AppResult<Uuid>;
```

## Dépendances nouvelles

Aucune. On réutilise l'existant.

| Crate | Présent | Usage dans cette spec |
|---|---|---|
| reqwest (rustls) | oui | Appels `/search`, déjà câblé avec timeout 3 s. |
| serde / serde_json | oui | Désérialisation étendue, blob `enrichment`. |
| askama / askama_axum | oui | Nouveaux templates de sélection. |
| axum | oui | Routes, `Form`, `Query`, `Redirect`. |
| uuid | oui | Identifiant d'audit. |

Justification du zéro nouveau crate : le besoin se couvre entièrement avec le flux
HTML server-side et le client HTTP existant. Ajouter HTMX ici serait du
sur-engineering : le parcours est une succession de pages, pas une mise à jour
partielle de DOM. Une fonction pure suffit pour la détection d'entrée, pas besoin
d'un trait ni d'une crate de parsing.

## Flux principal

```
                     Saisie utilisateur (POST /audit, champ siren_or_name)
                                      |
                          enrichment::input::classify
                  +-------------------+-------------------+
                  |                   |                   |
               Siren(9)           Siret(14)            Name(texte)
                  |                   |                   |
          resolve_one          resolve_one          search_entities
          (entité)             (entité+SIRET           (GET /search
                  |             contexte)               q=nom per_page=12)
                  |                   |                   |
                  |                   |          +--------+---------+
                  |                   |          | 0 résultat       | >=1 résultat
                  |                   |          v                  v
                  |                   |   message "aucun       redirect 303 vers
                  |                   |   résultat, reformulez" GET /audit/select-entity?q=
                  |                   |   (AC 7, pas d'audit)        |
                  |                   |                              v
                  |                   |                    page de sélection d'entité
                  |                   |                    (AC 4 ; AC 8 si tronqué)
                  |                   |                              |
                  |                   |                    POST /audit/select-entity
                  |                   |                    (siren choisi) -> resolve_one
                  |                   |                              |
                  |          (contexte = SIRET saisi)                |
                  |          pas d'étape établissement      nombre_etablissements_ouverts ?
                  |                   |                  +-----------+-----------+
                  |                   |                  | <= 1                  | > 1
                  |                   |                  v                       v
                  +-------------------+------------------+              search_establishments
                                      |                                         |
                            contexte = siège (défaut)              page de sélection établissement
                                      |                            (siège + matching actifs ; AC 9)
                                      |                                         |
                                      |                            POST /audit/select-establishment
                                      |                            (siret choisi -> contexte)
                                      |                                         |
                                      +--------------------+--------------------+
                                                           v
                                                   create_audit(company)
                                          tokio::join! enrichissements + INSERT
                                                           |
                                                   Redirect /audit/:id/step/1
```

Le chemin SIREN direct (colonne gauche) est identique à l'actuel : une résolution,
puis `create_audit`. C'est la garantie de non-régression de l'AC 13.

### Stratégie de sélection d'établissement et dégradation gracieuse (AC 9, 10, 11)

C'est le point dur. La liste exhaustive des établissements actifs n'est pas
garantie par `/search`. Stratégie pragmatique assumée :

1. On décide d'OFFRIR le choix d'établissement uniquement si
   `nombre_etablissements_ouverts > 1` (compteur fiable, toujours présent). Sinon
   (AC 11), pas de page : le siège unique devient le contexte automatiquement.
2. Quand on offre le choix, on construit la liste affichable ainsi :
   - le `siege` est toujours présent (hors mode minimal) et constitue le choix
     par défaut, présélectionné et marqué "Siège" ;
   - on y ajoute les `matching_etablissements` filtrés sur `etat_administratif == "A"`,
     dédupliqués par SIRET (le siège peut déjà y figurer).
3. Comme `matching_etablissements` est VIDE sur une recherche par SIREN pur, on
   relance la requête avec `nom_complet` comme `q` et `limite_matching_etablissements=100`
   pour peupler la liste. C'est exactement le point tranché par la recherche API.
4. Dégradation gracieuse explicite : si après cette requête la liste se réduit au
   seul siège (grande entité non énumérable, ou matching toujours vide), on
   n'affiche pas une fausse liste. On propose le siège comme établissement de
   contexte par défaut, avec une mention sobre indiquant que seul le siège est
   disponible automatiquement et que l'audit porte de toute façon sur l'entité
   entière au niveau SIREN. On ne prétend jamais lister exhaustivement les
   établissements d'une grande entité (hors scope, spec). Si même le siège manque
   (cas extrême de diffusion partielle), on retombe sur l'absence d'établissement
   de contexte : l'audit se crée quand même sur le SIREN, `context_siret = None`.

Limite résiduelle assumée et à signaler dans tasks : pour une entité à des
centaines ou milliers d'établissements (ex La Poste), la page ne montrera que le
siège plus au plus 100 établissements qui matchent le nom, jamais la liste complète.
La spec le place explicitement hors scope. Une énumération exhaustive demanderait
l'API Sirene INSEE, non couverte ici.

### Borne d'affichage et tri (questions ouvertes de la spec)

- **Borne d'affichage des entités** : 12. Au-dessus de ~12 cartes, la page perd en
  lisibilité sur mobile. `per_page` API autorise jusqu'à 25 ; on requête `per_page=12`.
  Choix sobre, une seule colonne de cartes scannable d'un coup d'oeil.
- **Tri** : on conserve le tri par défaut de l'API (score de pertinence Elasticsearch).
  L'API n'expose pas de paramètre `sort` documenté et fiable. Trier côté client par
  taille ou activité induirait en erreur (la première carte ne serait plus la plus
  pertinente). On garde donc l'ordre API, qui place en tête la meilleure
  correspondance textuelle.
- **Message de troncature (AC 8)** : `truncated = true` dès que
  `total_results > entities.len()`. Quand `total_results` vaut 10000 (plafond API),
  on affiche un message renforcé invitant à préciser (ajouter une ville ou un code
  postal au terme), sans prétendre à un comptage exact au-delà de 10000. La page
  affiche au plus 12 cartes dans tous les cas.

## Erreurs

On réutilise `AppError` au maximum. `BadRequest(String)` couvre déjà le cas
"aucun résultat" (AC 7) avec un message clair invitant à reformuler. `Http(_)`
couvre les échecs réseau, déjà mappé en 500.

Pour l'AC 12 (API indisponible ou timeout 3 s : message compréhensible, pas de
crash, pas d'audit partiel), on ajoute une variante dédiée plutôt que de laisser
remonter une erreur reqwest brute :

```rust
/// L'API d'identification d'entreprise est indisponible ou a dépassé le délai.
/// L'utilisateur est invité à réessayer. Aucun audit n'est créé. Mappée en 503.
#[error("service d'identification indisponible, veuillez reessayer")]
CompanyLookupUnavailable,
```

Mapping HTTP : 503 Service Unavailable, message FR sobre sans em dash ni emoji.
Le détail technique reqwest est tracé côté serveur, jamais exposé au client. Les
appels de `resolve_one` et `search_entities` convertissent un échec réseau ou un
timeout en `CompanyLookupUnavailable`. Point clé pour l'AC 12 : aucune création
d'audit n'a lieu avant que l'entité ne soit résolue, donc un échec d'identification
ne produit jamais d'audit partiel. La dégradation gracieuse des AUTRES sources
d'enrichissement (INSEE, GitHub, etc.) reste inchangée : un échec y enregistre
`null`, mais l'identification, elle, est bloquante par nature.

## Stratégie de tests

### Unit (priorité, fonctions pures)

- `input::classify` : table de cas. 9 chiffres -> Siren ; 14 chiffres -> Siret ;
  nom alpha -> Name ; numérique de longueur 10/11/12 -> Name ; chaîne avec espaces
  ("123 456 789") -> Siren après nettoyage ; chaîne vide déjà gérée en amont ;
  nom contenant des chiffres ("Web3 SAS") -> Name. Couvre AC 1, 2, 3.
- Parsing API : tests de désérialisation sur des fixtures JSON tirées des exemples
  réels de la recherche API (Carrefour multi-entités, La Poste multi-établissements,
  résolution par SIREN avec `matching_etablissements` vide). Vérifie :
  - `search_entities` construit bien N `EntityChoice` avec nom, SIREN, adresse,
    libellé NAF résolu (AC 4) ;
  - `truncated` vrai quand `total_results > len`, message renforcé à 10000 (AC 8) ;
  - une entité unique donne une liste de 1, signal pour enchaîner sans page (AC 6) ;
  - zéro résultat -> erreur BadRequest claire (AC 7) ;
  - `search_establishments` filtre bien `etat_administratif == "A"`, déduplique le
    siège, et retombe sur le siège seul quand matching est vide (dégradation, AC 11).
- `naf_label` est déjà testé ; on vérifie juste que `EntityChoice` l'invoque.

### Integration

- Mock du serveur `/search` (réutiliser le mécanisme déjà en place pour les autres
  clients enrichment, base URL configurable via `recherche_entreprises_base`).
  Scénarios : nom ambigu -> 200 avec plusieurs entités ; nom unique -> 1 entité ;
  nom inconnu -> 0 ; SIREN -> 1 entité, matching vide ; SIRET -> entité plus 1
  établissement ; timeout simulé -> `CompanyLookupUnavailable`, aucun INSERT en base.
- Handlers : `POST /audit` avec un SIREN crée directement l'audit (parité avec
  l'actuel, AC 13) ; avec un nom ambigu redirige 303 vers select-entity ; avec un
  nom inconnu rend un message d'absence sans créer d'audit. `POST /audit/select-entity`
  sur entité mono-établissement saute la page établissement ; sur multi-établissements
  affiche la page. `POST /audit/select-establishment` persiste bien le SIRET de
  contexte dans `enrichment.company.context_siret`.

### End to end (manuel, cargo run)

- Taper "carrefour" -> page de sélection avec plusieurs cartes, choisir une entité,
  vérifier le SIREN porté jusqu'au questionnaire (AC 5).
- Taper un SIREN connu -> audit direct, aucune page intermédiaire (AC 1, 13).
- Taper un SIRET -> audit direct, adresse de contexte = celle du SIRET (AC 2).
- Couper le réseau ou pointer la base URL sur un port mort -> message d'indisponibilité,
  pas de page d'erreur brute, pas d'audit créé (AC 12).
- Vérifier au clavier seul (Tab, Entrée) que les cartes de sélection sont focusables,
  avec focus visible bordeaux (AC 14), et que tous les libellés sont en FR accentué
  sans em dash ni emoji (AC 15).

### Accessibilité (AC 14)

Les cartes de sélection sont des `<button>` ou des `<label>` enveloppant un
`<input type="radio">` au sein d'un `<form>`, jamais une `<ul>` de `<div>` cliquables.
Chaque entité ou établissement est une option de formulaire native, donc focusable
et activable au clavier par construction. Le bouton de validation est un vrai
`<button type="submit">`. État de focus visible via la règle de focus bordeaux du
design system (`static/css/styles.css`). On réutilise les classes de cartes et de
boutons existantes, on n'introduit pas de nouvelle palette.

## i18n et rendu épinglé FR (AC 15)

Cohérent avec les specs 02 et 03 : rendu épinglé en FR, anglais préparé mais non
exposé. On ajoute les chaînes nouvelles (titres de page de sélection, libellés
"Siège", "Choisir", message de troncature, message d'absence de résultat, mention
de dégradation établissement) au catalogue i18n existant, sous une nouvelle section
`DisambiguationStrings` dans `catalog.rs`, en FR et EN. Les handlers récupèrent les
libellés via `Catalog::global().get(Locale::Fr)` exactement comme `report.rs` le
fait déjà (locale forcée à `Locale::Fr`). On réutilise `company_profile::naf_label`
et `size_label`, qui sont déjà bilingues, pour les libellés d'activité et de taille.
Tous les textes ajoutés sont en FR avec accents corrects, sans em dash, sans emoji.

## Migration et compatibilité

- **Aucune migration SQL.** Le SIRET et l'adresse de contexte tiennent dans le blob
  `enrichment.company` déjà persisté. La table `assessment` est inchangée, le niveau
  d'évaluation reste le SIREN (hors scope : pas de scoring par établissement).
- **Non-régression du chemin direct (AC 13)** : `start_audit` continue d'accepter
  le même formulaire. Le SIREN saisi suit exactement le même enchaînement
  identification puis `create_audit` qu'avant, via la fonction extraite. Le seul
  changement de comportement observable est l'apparition d'une page de sélection
  quand un nom est ambigu, ce qui est précisément l'objet de la spec.
- **Client `find`** : remplacé par `resolve_one` / `search_entities`. Le test
  unitaire existant `to_company_*` est conservé en adaptant la construction des
  fixtures aux champs ajoutés (tous `Option`, donc rétrocompatibles).
- **`Company`** : deux champs `Option` ajoutés, sérialisation rétrocompatible. Les
  audits déjà en base (sans ces champs) restent lisibles : `company_profile::derive`
  ne lit que `company.address`, déjà présent.
- **home.html** : ajustement de libellé et de placeholder seulement, aucune logique.

## Estimation

- Taille : environ 320 lignes de Rust (input ~60, recherche_entreprises étendu
  ~140, enrich handlers et orchestration ~100, error et i18n ~20) plus environ
  160 lignes de templates HTML (select_entity, select_establishment, partial),
  hors tests. Tests : environ 200 lignes.
- Effort : environ 6 à 8 heures cumulées (parsing API et dégradation établissement
  sont la part la plus délicate).
- Nombre de tâches estimées : environ 9 (détection d'entrée, extension client,
  fonction create_audit extraite, dispatch start_audit, page entité, page
  établissement avec dégradation, variante d'erreur, i18n, accessibilité et e2e).

## Risques résiduels

- **Énumération non exhaustive des grandes entités** : assumé et hors scope. La
  page établissement montre le siège plus au plus 100 matching. Mitigation déjà
  prévue : mention de dégradation, repli sur le siège. Une vraie liste exhaustive
  exigerait l'API Sirene INSEE, à documenter dans une spec ultérieure.
- **Rate limit 7 req/s partagé** : la sélection d'établissement déclenche une
  requête supplémentaire (re-requête par nom_complet). Reste très en deçà de la
  limite pour un usage interactif. Prévoir le mapping d'un HTTP 429 vers
  `CompanyLookupUnavailable` par sécurité.
- **`total_results` plafonné à 10000** : on ne le traite jamais comme un comptage
  exact au-delà du plafond, uniquement comme signal "trop ambigu, précisez".
- **Re-requête par nom_complet ambiguë** : sur un nom_complet lui-même partagé par
  plusieurs entités, la re-requête pour peupler matching pourrait ramener des
  établissements d'homonymes. Mitigation : filtrer les `matching_etablissements`
  sur le SIREN de l'entité choisie en plus de `etat_administratif == "A"`.
- **Diffusion partielle INSEE** (`statut_diffusion = P`) : adresse ou SIRET masqués.
  Tous les champs en `Option`, omission propre, jamais de panic.

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
