# API Recherche d'Entreprises (data.gouv.fr)

Note de reference pour l'ecriture et l'extension du client Rust (reqwest + rustls). Cette note se concentre sur les besoins de la spec 12 (desambiguisation d'entreprise) : lister les etablissements (SIRET) d'une entite et gerer les recherches multi-resultats. Le client actuel `src/enrichment/recherche_entreprises.rs` ne consomme aujourd'hui que `siren`, `nom_complet`, `nom_raison_sociale`, `activite_principale`, `tranche_effectif_salarie` et `siege.adresse`. Ce document documente les champs supplementaires necessaires a la spec 12.

Date de recherche et de test reel : 2026-05-31. Tous les exemples ci-dessous proviennent d'appels curl reels effectues ce jour. Sources officielles citees en fin de note.

## Resume executif

- API publique, gratuite, **sans authentification**. URL de base : `https://recherche-entreprises.api.gouv.fr`.
- Donnees issues de l'INSEE (base Sirene) et de l'INPI (RNE). Pas de cle, pas de quota par compte.
- Rate limit : **7 appels par seconde** (partage, pas par cle). L'administration peut le baisser en cas de surcharge.
- Latence observee : environ 0,2 a 0,3 seconde sur une recherche par nom courant. Compatible avec le timeout projet de 3 secondes.
- Point critique spec 12, tranche d'emblee : **les etablissements ne sont PAS exposes integralement par `/search`**. Le champ `matching_etablissements` ne contient QUE les etablissements dont l'adresse ou les attributs matchent le terme recherche, plafonne par `limite_matching_etablissements` (defaut 10, max 100). Pour une recherche par SIREN pur (9 chiffres) ce tableau est VIDE, meme si l'entite a des centaines d'etablissements. Voir section 2 et "Impact sur la spec 12".
- L'enveloppe expose `total_results`, mais ce nombre est **plafonne a 10000** et la pagination est bornee en consequence.

## 1. Endpoint de recherche par nom

### URL et methode

- Methode : `GET`
- Chemin : `/search`
- URL complete : `https://recherche-entreprises.api.gouv.fr/search?q=<nom>`

### Parametres de query utiles

- `q` : terme de recherche plein texte. Accepte un nom, une raison sociale, un SIREN (9 chiffres) ou un SIRET (14 chiffres). Obligatoire pour `/search`.
- `page` : numero de page, base **1**. Borne basse `1` (un `page=0` renvoie HTTP 400).
- `per_page` : nombre de resultats par page. **Borne `1` a `25`, defaut `10`**. Un `per_page=0` ou `per_page=26` renvoie HTTP 400 avec le message `Veuillez indiquer un parametre per_page entre 1 et 25, par defaut 10`.
- `limite_matching_etablissements` : nombre d'etablissements remontes dans `matching_etablissements` par resultat. **Borne `1` a `100`, defaut `10`**. Au-dela, HTTP 400 avec message `Veuillez indiquer un parametre matching_size entre 1 et 100, par defaut 10`. Parametre cle pour la spec 12 (voir section 2).
- `minimal` : `true` pour une reponse allegee. Retire notamment `siege`, `matching_etablissements`, `complements`, `dirigeants` et `finances`. A NE PAS utiliser pour la spec 12 puisqu'il supprime justement les etablissements et le siege.
- Filtres confirmes acceptes (HTTP 200) pour reduire le bruit sur un nom courant : `code_postal`, `departement`, `activite_principale` (code NAF), `section_activite_principale`, `nature_juridique`, `categorie_entreprise` (`PME`, `ETI`, `GE`), `etat_administratif`, plus une famille de booleens `est_*` (`est_association`, etc.).
- Tri : non parametrable de facon documentee. Le tri par defaut est un score de pertinence Elasticsearch. "Non verifie" : aucun parametre `sort`/`order` n'a ete confirme.

### Enveloppe de reponse

```json
{
    "results": [ ... ],
    "total_results": 10000,
    "page": 1,
    "per_page": 1,
    "total_pages": 10000
}
```

- `total_results` : nombre total de correspondances, mais **plafonne a 10000**. Un nom tres courant (teste avec "carrefour") renvoie `total_results = 10000` meme si le total reel est inferieur ou superieur. Ne pas traiter ce nombre comme exact au-dela de 10000 ; le traiter comme "au moins 10000, trop ambigu".
- `total_pages` = `total_results / per_page` arrondi, donc lui aussi plafonne. Avec `per_page=1` on observe `total_pages = 10000`.
- La pagination reelle accessible est donc limitee a `page * per_page <= 10000` environ.

## 2. Structure d'un resultat (`results[]`)

Champs reellement renvoyes et utiles ici (verifies sur la reponse Carrefour SIREN 503932568). Tous les libelles sont en francais et stables.

### Au niveau entite

- `siren` : 9 chiffres, toujours present (le seul champ non optionnel observe).
- `nom_complet` : nom d'affichage, peut inclure un sigle entre parentheses (ex `CARREFOUR (CTIM)`).
- `nom_raison_sociale` : raison sociale brute.
- `sigle` : souvent `null`.
- `activite_principale` : code NAF/APE de l'entite (ex `68.32A`). C'est le code Naf revision en cours.
- `activite_principale_naf25` : code NAF dans la nomenclature 2025 (ex `81.10Y`). Coexiste avec le precedent.
- **Pas de libelle NAF en clair au niveau racine.** Confirme : aucun champ de type `libelle_activite_principale`. On ne dispose que du CODE. Le libelle doit etre resolu via une table NAF locale (deja un besoin connu du projet). `section_activite_principale` donne en revanche la lettre de section (ex `L` pour activites immobilieres).
- `nature_juridique` : code categorie juridique INSEE (ex `9110`).
- `categorie_entreprise` : `PME` / `ETI` / `GE` ou `null`.
- `tranche_effectif_salarie` : code tranche INSEE (ex `NN` quand non renseigne, `32` pour une tranche ETI). Deja normalise par `tranche_to_bucket` dans le client actuel.
- `etat_administratif` : `A` (actif) ou `C` (cesse) au niveau entite.
- `date_creation`, `date_fermeture` : dates ISO `AAAA-MM-JJ`, `date_fermeture` souvent `null`.
- `nombre_etablissements` : nombre TOTAL d'etablissements de l'entite (ouverts + fermes). Ex La Poste : `13120`.
- `nombre_etablissements_ouverts` : nombre d'etablissements actifs. Ex La Poste : `9088`. **Ces deux compteurs sont fiables et toujours presents**, contrairement a la liste detaillee.
- `dirigeants` : tableau, souvent vide pour les grandes structures.
- `complements` : objet de drapeaux booleens (`est_association`, `est_ess`, `est_rge`, `est_qualiopi`, etc.). Pas necessaire pour la spec 12.
- `finances` : souvent `null`.

### `siege` (etablissement siege)

Objet present sauf en mode `minimal=true`. Contient l'etablissement principal :

- `siret` : 14 chiffres du siege (ex `50393256800010`).
- `adresse` : adresse complete sur une ligne (ex `1 AVENUE DES ECOLES 06110 LE CANNET`). C'est ce que lit le client actuel.
- `code_postal`, `libelle_commune`, `commune` (code INSEE commune), `departement`, `region`.
- Composants d'adresse separes : `numero_voie`, `type_voie`, `libelle_voie`, `complement_adresse`, `cedex`.
- `coordonnees`, `latitude`, `longitude` : geoloc en chaine.
- `est_siege` : `true` pour le siege.
- `etat_administratif` : `A` (ouvert) ou `C` (ferme) au niveau etablissement.
- `statut_diffusion_etablissement` : `O` ou `P` (diffusion partielle, donnees masquees par l'INSEE).
- `activite_principale`, `tranche_effectif_salarie` au niveau etablissement.
- `nom_commercial`, `liste_enseignes` : souvent `null`.

### `matching_etablissements` (le point critique)

Tableau d'etablissements **filtres par pertinence vis-a-vis du terme `q`**, et non la liste complete des etablissements de l'entite. Comportement verifie :

- Recherche par **nom** (`q=la poste`) : `matching_etablissements` contient les etablissements dont le nom/l'adresse matche, jusqu'a `limite_matching_etablissements`. Pour La Poste avec `limite_matching_etablissements=100`, on obtient bien 100 etablissements, alors que l'entite en compte 13120. Donc meme au maximum, **on n'obtient jamais la liste exhaustive** des grandes entites.
- Recherche par **SIREN pur** (`q=652014051`) : `matching_etablissements` est **VIDE** (`len = 0`), meme avec `limite_matching_etablissements=100`, alors que `nombre_etablissements = 7`. Le SIREN ne matche aucun etablissement textuellement.
- Recherche par **SIRET** (`q=35600000024221`) : `matching_etablissements` contient exactement l'etablissement vise (1 element), avec son `siret`, `etat_administratif`, `libelle_commune`, etc., rattache a l'entite parente.

Sous-champs d'un element de `matching_etablissements` (verifies) :

- `siret`, `est_siege`, `ancien_siege`.
- `etat_administratif` : `A` (ouvert) / `C` (ferme). **C'est le champ qui distingue actif de ferme.**
- `adresse`, `code_postal`, `libelle_commune`, `commune`, `region`, `epci`, `latitude`, `longitude`.
- `activite_principale`, `activite_principale_naf25`, `tranche_effectif_salarie`.
- `date_creation`, `date_debut_activite`, `date_fermeture`.
- `nom_commercial`, `liste_enseignes` (souvent `null`).
- `statut_diffusion_etablissement`.

Important : `matching_etablissements` peut contenir des etablissements fermes (`etat_administratif = C`) selon le matching. Le code de la spec 12 doit filtrer sur `etat_administratif == "A"` pour ne presenter que les etablissements ouverts.

## 3. Recherche par identifiant (SIREN et SIRET)

Il n'existe **pas d'endpoint dedie par identifiant**. Tout passe par `/search?q=`.

- **Par SIREN (9 chiffres)** : `GET /search?q=652014051` renvoie `total_results = 1` et l'entite correspondante. Utile pour resoudre une entite a partir d'un SIREN deja connu (cas d'entree principal du projet). Mais comme vu ci-dessus, `matching_etablissements` est alors VIDE ; on recupere l'entite, son `siege`, et les compteurs `nombre_etablissements` / `nombre_etablissements_ouverts`, mais pas la liste des etablissements.
- **Par SIRET (14 chiffres)** : `GET /search?q=35600000024221` renvoie l'entite parente (`siren`, `nom_complet`) ET l'etablissement cible dans `matching_etablissements` (1 element). Si le SIRET n'existe pas dans Sirene, `total_results = 0` (verifie avec un SIRET invente).

Consequence : `/search` sert a la fois de resolution par nom, par SIREN et par SIRET, mais aucune de ces formes ne donne la liste exhaustive des etablissements actifs d'une entite.

## 4. Limites

- **Rate limit** : 7 appels par seconde, partage entre tous les utilisateurs (source data.gouv.fr). Reductible par l'administration en cas de surcharge. Comportement exact en depassement non teste ; prevoir la gestion d'un HTTP 429 et la degradation gracieuse.
- **Plafond de resultats** : `total_results` plafonne a 10000. Au-dela, le nombre n'est pas exact et signale surtout une recherche trop ambigue.
- **`per_page`** : max 25.
- **`limite_matching_etablissements`** : max 100. Plafond dur sur le nombre d'etablissements detailles par resultat, donc **impossible d'enumerer tous les etablissements d'une grande entite via cette API**.
- **Latence** : environ 0,2 a 0,3 seconde mesuree sur "carrefour". Compatible avec le timeout projet de 3 secondes. Aucune authentification a negocier, donc pas de surcout de token.
- **Nom tres courant** : renvoie jusqu'a 10000 correspondances. La page de selection d'entite (spec 12) doit afficher au plus une page (`per_page` 10 a 25) et inviter a affiner via `code_postal` ou `departement`.
- **Diffusion partielle** : certaines entites/etablissements ont `statut_diffusion = P` ; adresse et certains champs peuvent etre masques par l'INSEE. Tout desserialiser en `Option`.

## 5. Exemples concrets

### Exemple A : nom ambigu (plusieurs entites)

```bash
curl -s "https://recherche-entreprises.api.gouv.fr/search?q=carrefour&per_page=2&page=1"
```

Extrait tronque aux champs utiles a la desambiguisation d'entite :

```json
{
    "total_results": 10000,
    "page": 1,
    "per_page": 2,
    "total_pages": 5000,
    "results": [
        {
            "siren": "503932568",
            "nom_complet": "CARREFOUR",
            "nom_raison_sociale": "CARREFOUR",
            "activite_principale": "68.32A",
            "etat_administratif": "A",
            "nombre_etablissements": 1,
            "nombre_etablissements_ouverts": 1,
            "siege": {
                "siret": "50393256800010",
                "adresse": "1 AVENUE DES ECOLES 06110 LE CANNET",
                "code_postal": "06110",
                "libelle_commune": "LE CANNET",
                "etat_administratif": "A",
                "est_siege": true
            }
        },
        {
            "siren": "510761505",
            "nom_complet": "CARREFOUR (CTIM)",
            "nom_raison_sociale": "CARREFOUR",
            "sigle": "CTIM",
            "activite_principale": "68.32A",
            "nombre_etablissements": 1,
            "nombre_etablissements_ouverts": 1,
            "siege": {
                "siret": "51076150500013",
                "adresse": "15 AVENUE DES ECOLES 06110 LE CANNET",
                "code_postal": "06110",
                "libelle_commune": "LE CANNET",
                "est_siege": true
            }
        }
    ]
}
```

Pour la page de selection d'entite, on dispose de tout le necessaire : `siren`, `nom_complet`, `siege.adresse`, `activite_principale`, `nombre_etablissements_ouverts`.

### Exemple B : entite a plusieurs etablissements

```bash
curl -s "https://recherche-entreprises.api.gouv.fr/search?q=la+poste&per_page=1&limite_matching_etablissements=3"
```

Extrait :

```json
{
    "total_results": 10000,
    "results": [
        {
            "siren": "356000000",
            "nom_complet": "LA POSTE",
            "nombre_etablissements": 13120,
            "nombre_etablissements_ouverts": 9088,
            "matching_etablissements": [
                {
                    "siret": "35600000024221",
                    "etat_administratif": "A",
                    "est_siege": false,
                    "adresse": "... 72300 SABLE-SUR-SARTHE",
                    "code_postal": "72300",
                    "libelle_commune": "SABLE-SUR-SARTHE"
                },
                {
                    "siret": "35600000024230",
                    "etat_administratif": "A",
                    "est_siege": false,
                    "code_postal": "72120",
                    "libelle_commune": "SAINT-CALAIS"
                },
                {
                    "siret": "35600000024249",
                    "etat_administratif": "A",
                    "est_siege": false,
                    "code_postal": "72380",
                    "libelle_commune": "SAINTE-JAMME-SUR-SARTHE"
                }
            ]
        }
    ]
}
```

On voit que `matching_etablissements` ne ramene que 3 etablissements (la limite demandee) sur 9088 ouverts. Pour cibler une zone precise, ajouter un filtre `code_postal` ou `departement` au `q`.

### Exemple C : resolution par SIREN connu

```bash
curl -s "https://recherche-entreprises.api.gouv.fr/search?q=652014051"
```

Renvoie `total_results = 1`, l'entite CARREFOUR (SIREN 652014051), `nombre_etablissements = 7`, `nombre_etablissements_ouverts = 1`, et `matching_etablissements = []` (vide, car un SIREN ne matche aucun etablissement textuellement).

## 6. Recommandations d'integration pour la spec 12

### Page de selection d'entite (multi-resultats sur un nom)

Appeler `GET /search?q=<saisie>&per_page=10` (ou jusqu'a 25). Pour chaque element de `results`, afficher :

- `nom_complet` (titre de la ligne), avec `sigle` si present.
- `siren` (identifiant a retenir).
- `siege.adresse` ou a defaut `siege.code_postal` + `siege.libelle_commune` pour distinguer les homonymes geographiquement.
- `activite_principale` (resolu en libelle via table NAF locale, car l'API ne fournit pas le libelle).
- `nombre_etablissements_ouverts` comme indice de taille.
- Filtrer ou griser les entites `etat_administratif = "C"` (cessees).

Si `total_results` vaut 10000, afficher un message invitant a preciser (ajouter ville/code postal). Possibilite de re-interroger avec un filtre `code_postal` ou `departement`.

### Page de selection d'etablissement (pour une entite choisie)

C'est ici que la limite de l'API mord. Deux strategies selon le cas :

- **Si l'entite a peu d'etablissements** (`nombre_etablissements_ouverts` faible, par exemple <= 100) : appeler `/search?q=<nom ou siren>&limite_matching_etablissements=100`. Mais attention, sur une recherche par SIREN pur le tableau est vide ; il faut donc relancer avec le `nom_complet` comme `q` pour peupler `matching_etablissements`. Filtrer cote client sur `etat_administratif == "A"`. Afficher `siret`, `adresse`, `code_postal`, `libelle_commune`, `est_siege`.
- **Si l'entite a beaucoup d'etablissements** (centaines ou milliers, ex La Poste) : cette API ne peut PAS lister tous les etablissements. Proposer une recherche assistee : l'utilisateur tape une ville ou un code postal, et on appelle `/search?q=<nom> <ville>` ou avec un filtre `code_postal`, puis on lit `matching_etablissements`. Le siege reste toujours disponible directement via `siege` comme choix par defaut.

Dans tous les cas, le `siege` (toujours present hors mode `minimal`) constitue le choix d'etablissement par defaut le plus sur.

### Degradation gracieuse

- Si `matching_etablissements` est vide ou insuffisant (cas SIREN pur, ou grande entite), **se rabattre sur `siege`** comme etablissement unique propose, et signaler a l'utilisateur que seul le siege est disponible automatiquement (saisie manuelle d'un SIRET possible en complement).
- Si l'API echoue (timeout 3 s, 429, 5xx), suivre la regle projet : enregistrer `null` dans l'enrichment et continuer le pipeline. La desambiguisation se replie alors sur la saisie SIREN/SIRET directe de l'utilisateur.
- Pour completer la liste exhaustive des etablissements d'une entite (besoin non couvert par cette API), la source adaptee est l'**API Sirene de l'INSEE** (endpoint etablissements par SIREN), a documenter separement si la spec 12 l'exige. "Non verifie" dans le cadre de cette note.

### Champs a ajouter au client Rust

Le client actuel (`src/enrichment/recherche_entreprises.rs`) lit `per_page=1` et un sous-ensemble de champs. Pour la spec 12, il faut etendre la desserialisation a :

- `nombre_etablissements`, `nombre_etablissements_ouverts` (sur `ApiResult`).
- `etat_administratif` (entite et etablissement).
- `siege` enrichi : `siret`, `code_postal`, `libelle_commune`, `est_siege`, `etat_administratif`.
- `matching_etablissements` : nouveau struct avec `siret`, `etat_administratif`, `adresse`, `code_postal`, `libelle_commune`, `est_siege`.
- Tous ces champs en `Option<T>` (diffusion partielle, mode minimal, absence frequente).
- Conserver `per_page` configurable (max 25) et ajouter `limite_matching_etablissements` au besoin.

## Impact sur la spec 12

Question ouverte tranchee : **NON, les etablissements ne sont pas disponibles en un seul appel `/search` de facon exhaustive.**

- En un appel, on obtient de maniere fiable : l'entite, son `siege` (1 etablissement, le principal), et les compteurs `nombre_etablissements` / `nombre_etablissements_ouverts`.
- `matching_etablissements` ne donne QUE les etablissements qui matchent le terme `q`, plafonne a 100 (`limite_matching_etablissements`). Pour une recherche par SIREN pur il est vide ; pour une grande entite il est tronque. Donc on ne peut pas garantir la liste complete des etablissements actifs via cette API.
- Strategie retenue pour la spec 12 :
  1. Selection d'entite : un appel `/search?q=<nom>&per_page=10` suffit, tous les champs d'affichage sont la.
  2. Selection d'etablissement : proposer le `siege` par defaut ; pour les autres etablissements, faire une recherche assistee par ville/code postal qui peuple `matching_etablissements`, en relancant avec le `nom_complet` comme `q` (pas le SIREN) et `limite_matching_etablissements=100`, puis filtrer `etat_administratif == "A"`.
  3. Pour une enumeration exhaustive (grandes entites), prevoir l'API Sirene INSEE en source complementaire, ou la saisie manuelle de SIRET.
  4. Degradation gracieuse : repli sur le `siege` seul, puis sur la saisie utilisateur si l'API echoue.

## Sources

- https://recherche-entreprises.api.gouv.fr/docs/ (documentation ReDoc officielle)
- https://www.data.gouv.fr/dataservices/api-recherche-dentreprises (fiche officielle, rate limit 7 req/s, sources INSEE et INPI)
- https://github.com/annuaire-entreprises-data-gouv-fr/search-api (depot du moteur de recherche)
- Tests reels curl effectues le 2026-05-31 : recherches par nom (carrefour, la poste), par SIREN (652014051, 503932568, 356000000), par SIRET (35600000024221), bornes de pagination (`per_page` 1 a 25, `page` >= 1), `limite_matching_etablissements` 1 a 100, mesure de latence (~0,2 s), plafond `total_results` a 10000.
