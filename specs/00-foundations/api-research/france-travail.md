# API France Travail - Offres d'emploi v2

Note de référence pour l'écriture du client Rust (reqwest + rustls). Cette note documente l'authentification OAuth2, le endpoint de recherche, le format de réponse, les quotas et les pièges. Elle remplace l'hypothèse simplifiée presente dans `PUBLIC_DATA_SOURCES.md` section 5 (le parametre `entreprise=<siret>` qui y figure n'est PAS confirme par la documentation, voir section "Pièges").

Date de recherche : 2026-05-30. Sources officielles citees en fin de note.

## Resume executif

- L'API est gratuite mais necessite un enregistrement prealable d'une application sur francetravail.io et l'abonnement explicite a l'API "Offres d'emploi v2" dans le catalogue.
- Auth : OAuth2 `client_credentials`. Le scope EXACT est le piege numero un (voir section 1).
- Le endpoint de recherche renvoie un code HTTP 206 (Partial Content) en cas de succes paginé, et 200 seulement quand le resultat tient en entier. Notre client doit traiter 200 ET 206 comme des succes.
- Point critique pour notre cas d'usage : aucune source consultee ne documente un filtre de recherche par SIRET ni par SIREN. Le filtrage par entreprise se fait via `motsCles` (recherche plein texte sur le nom). On doit donc rechercher par NOM puis filtrer cote client sur `entreprise.siret` quand ce champ est present. Voir section "Implications pour notre client Rust".

## 1. Authentification OAuth2

### Endpoint de token

- Methode : `POST`
- URL : `https://entreprise.francetravail.fr/connexion/oauth2/access_token`
- Query string obligatoire : `?realm=/partenaire`

Le `realm=/partenaire` est obligatoire et fait partie integrante de l'URL d'authentification. C'est un piege frequent : sans ce realm l'authentification echoue. L'URL complete encodee est :

```
https://entreprise.francetravail.fr/connexion/oauth2/access_token?realm=%2Fpartenaire
```

### Corps de la requete

- Header : `Content-Type: application/x-www-form-urlencoded`
- Body (form-urlencoded) :

```
grant_type=client_credentials
client_id=<VOTRE_CLIENT_ID>
client_secret=<VOTRE_CLIENT_SECRET>
scope=api_offresdemploiv2 o2dsoffre
```

### Scope exact (piege numero un)

Le scope requis pour l'API Offres d'emploi v2 est la combinaison de DEUX valeurs separees par un espace :

```
api_offresdemploiv2 o2dsoffre
```

- `api_offresdemploiv2` : nom de l'API.
- `o2dsoffre` : scope fonctionnel d'acces aux offres.

Donner uniquement `api_offresdemploiv2` ne suffit pas. Les deux doivent etre presents. Historiquement certaines docs montraient aussi un prefixe `application_<client_id>` devant le scope ; ce prefixe n'apparait pas dans les exemples recents verifies et le couple ci-dessus fonctionne pour les comptes partenaires actuels. Si l'activation est recente, verifier le scope exact affiche dans le tableau de bord de l'application sur francetravail.io.

### Format de la reponse

Reponse `200 OK`, JSON :

```json
{
    "access_token": "eyJ...",
    "scope": "api_offresdemploiv2 o2dsoffre",
    "token_type": "Bearer",
    "expires_in": 1499
}
```

- `expires_in` est en secondes. Valeur observee de l'ordre de 1499 (environ 25 minutes). Non garanti contractuellement, traiter comme variable.
- Le jeton est un Bearer a placer dans le header `Authorization: Bearer <access_token>` des appels suivants.

### Comportement en cas d'erreur d'authentification (verifie)

Un POST avec des credentials invalides renvoie `400 Bad Request` avec un corps JSON explicite (teste reellement le 2026-05-30) :

```json
{
    "error_description": "Client authentication failed",
    "error": "invalid_client"
}
```

Cela confirme que le endpoint, le realm et le format form-urlencoded sont corrects : seul le couple client_id / client_secret etait faux lors du test. Notre client doit donc distinguer un 400 `invalid_client` (config / secret errone, non recuperable) d'une erreur reseau (recuperable).

### Obtention des credentials

1. Creer un compte sur https://francetravail.io/inscription
2. Creer une application dans l'espace developpeur.
3. S'abonner explicitement a l'API "Offres d'emploi v2" depuis le catalogue.
4. Recuperer `client_id` et `client_secret` generes pour l'application.

L'abonnement a l'API peut demander un delai d'activation. Tant que l'API n'est pas reellement attachee a l'application, le token peut etre delivre mais les appels au endpoint des offres renvoient 401 / 403. "Non verifie" : le delai exact d'activation n'est pas documente publiquement.

## 2. Endpoint de recherche d'offres

### URL et methode

- Methode : `GET`
- URL de base : `https://api.francetravail.io`
- Chemin : `/partenaire/offresdemploi/v2/offres/search`
- URL complete : `https://api.francetravail.io/partenaire/offresdemploi/v2/offres/search`

Header requis : `Authorization: Bearer <access_token>`.

### Parametres de query pertinents

Les parametres sont en camelCase. Liste des plus utiles pour notre cas d'usage :

- `motsCles` : recherche plein texte. Accepte plusieurs mots separes par virgule. C'est le SEUL levier confirme pour cibler une entreprise (par son nom) ou un metier (data scientist, ML engineer).
- `range` : pagination. Format `debut-fin` base zero, par exemple `0-149`. Maximum 150 resultats par requete. La fenetre totale accessible est limitee aux 1150 premieres offres (de `0-149` jusqu'a `1000-1149`).
- `commune` : code commune INSEE (exemple `75056` pour Paris).
- `departement` : code departement (exemple `75`).
- `typeContrat` : par exemple `CDI`, `CDD`, `MIS`, `LIB`.
- `codeROME` : code metier ROME pour cibler une famille de metiers.
- `minCreationDate` et `maxCreationDate` : bornes de date de creation au format ISO 8601 UTC `AAAA-MM-DDThh:mm:ssZ`. Utile pour ne regarder que les offres recentes (signal de dynamisme).
- `sort` : ordre de tri.

### Filtrage par entreprise (le point critique)

Aucune des sources officielles ou communautaires consultees ne documente un parametre de query permettant de filtrer la recherche par `siret`, `siren` ou identifiant d'entreprise. Le champ `entreprise` existe dans la REPONSE (objet imbrique avec `nom`, parfois `siret`), mais pas comme critere de la REQUETE.

En consequence le seul moyen de cibler une entreprise donnee est :

1. Recherche `motsCles=<nom de l'entreprise>` (eventuellement combinee a `departement` ou `commune` pour reduire le bruit).
2. Filtrage cote client sur le champ `entreprise.siret` de chaque resultat lorsqu'il est present, ou a defaut comparaison approximative sur `entreprise.nom`.

Voir section "Implications pour notre client Rust" pour la strategie retenue.

### Exemple de requete

Recherche d'offres data autour du nom d'une entreprise, premiere page :

```
GET /partenaire/offresdemploi/v2/offres/search?motsCles=ACME,data%20scientist&range=0-149
Host: api.francetravail.io
Authorization: Bearer eyJ...
```

## 3. Format de la reponse

### Structure globale

```json
{
    "resultats": [
        {
            "id": "1234567",
            "intitule": "Data Scientist H/F",
            "description": "Au sein de l equipe data ...",
            "dateCreation": "2026-05-12T09:30:00.000Z",
            "dateActualisation": "2026-05-20T10:00:00.000Z",
            "lieuTravail": {
                "libelle": "75 - PARIS 09",
                "latitude": 48.87,
                "longitude": 2.33,
                "codePostal": "75009",
                "commune": "75109"
            },
            "romeCode": "M1403",
            "romeLibelle": "Etudes et prospectives socio-economiques",
            "entreprise": {
                "nom": "ACME",
                "description": "Editeur de logiciels ...",
                "siret": "12345678900012",
                "entrepriseAdaptee": false
            },
            "typeContrat": "CDI",
            "typeContratLibelle": "Contrat a duree indeterminee",
            "natureContrat": "Contrat de travail",
            "experienceLibelle": "2 An(s)",
            "competences": [
                { "code": "123", "libelle": "Python", "exigence": "S" }
            ],
            "salaire": {
                "libelle": "Annuel de 45000 a 60000 euros"
            },
            "dureeTravailLibelle": "35H",
            "qualificationLibelle": "Cadre",
            "secteurActivite": "62",
            "secteurActiviteLibelle": "Programmation informatique"
        }
    ],
    "filtresPossibles": [
        {
            "filtre": "typeContrat",
            "agregation": [
                { "valeurPossible": "CDI", "nbResultats": 120 }
            ]
        }
    ]
}
```

### Champs utiles pour notre scoring

- `intitule` : titre du poste. Cle pour detecter data scientist, ML engineer, AI engineer.
- `description` : texte libre. Cle pour detecter LLM, RAG, MLOps, vector database, etc.
- `entreprise.nom` : nom employeur.
- `entreprise.siret` : SIRET de l'employeur quand present (voir pieges, souvent absent).
- `lieuTravail` : localisation.
- `dateCreation` / `dateActualisation` : fraicheur, signal de dynamisme recent.
- `competences` : liste de competences avec niveau d'exigence (`S` souhaite, etc.).
- `secteurActiviteLibelle`, `romeLibelle` : categorisation metier.

### Pagination et code HTTP 206 (piege connu)

Le endpoint de recherche utilise la semantique HTTP Partial Content :

- `200 OK` : la totalite des resultats demandes a ete renvoyee (le `range` couvre tout l'ensemble disponible).
- `206 Partial Content` : seul un sous-ensemble est renvoye (cas normal des que le total depasse la fenetre `range`). CE N'EST PAS UNE ERREUR.

Beaucoup de clients HTTP naifs traitent uniquement `200` comme succes et echouent sur `206`. Notre client DOIT accepter `200` et `206`.

Le header de reponse `Content-Range` indique la position et le total, par exemple :

```
Content-Range: offres 0-149/300749
Accept-Range: offres 150
```

Le nombre apres le `/` est le nombre TOTAL d'offres correspondant a la requete (ici 300749). C'est la source fiable pour le volume total, a parser depuis le header (et non depuis la longueur de `resultats`).

## 4. Rate limits et quotas

- Limite documentee : 10 appels par seconde (source data.gouv.fr, fiche API Offres d'emploi).
- Disponibilite annoncee : 99,8 pour cent.
- Fenetre de pagination : 1150 premieres offres maximum par recherche (range de `0-149` a `1000-1149`).
- Clause de la licence de reutilisation : l'API doit etre sollicitee au moins une fois toutes les 24 heures pour conserver un acces actif (article 5.2 de la licence). Sans incidence sur notre usage a la demande, mais a noter.

Comportement en cas de depassement du debit : "non verifie". Un code `429 Too Many Requests` est le comportement standard attendu, a confirmer en charge. Notre client doit de toute facon gerer 429 avec un backoff.

## 5. Pieges (recapitulatif)

- `realm=/partenaire` obligatoire dans l'URL du token, sinon echec d'auth.
- Scope EXACT `api_offresdemploiv2 o2dsoffre` (deux valeurs separees par un espace). Donner une seule valeur ne marche pas.
- `expires_in` court (environ 25 minutes), prevoir le renouvellement et le cache du jeton.
- Code `206 Partial Content` a traiter comme succes, pas comme erreur.
- Le volume total se lit dans le header `Content-Range` apres le `/`, pas dans la taille du tableau `resultats`.
- Le hote du token (`entreprise.francetravail.fr`) est DIFFERENT du hote des donnees (`api.francetravail.io`). Deux hosts distincts.
- Abonnement prealable a l'API dans le catalogue, distinct de la simple creation de l'application. Sans abonnement actif, token OK mais 401 / 403 sur les offres.
- `entreprise.siret` frequemment ABSENT de la reponse (offres deposees sans SIRET visible, ou anonymisees). Ne jamais supposer sa presence.
- Pas de filtre de requete par SIRET / SIREN. Le ciblage entreprise passe par `motsCles` sur le nom, donc bruite (homonymes, agences d'interim republiant pour le compte de l'entreprise, etc.).
- Champs souvent nuls ou absents : `salaire`, `entreprise.description`, `entreprise.siret`, `competences`. Tout desserialiser en `Option`.

## 6. Exemple curl pret a copier

Etape 1, obtenir le jeton :

```bash
curl -s -X POST \
    "https://entreprise.francetravail.fr/connexion/oauth2/access_token?realm=%2Fpartenaire" \
    -H "Content-Type: application/x-www-form-urlencoded" \
    -d "grant_type=client_credentials" \
    -d "client_id=$FT_CLIENT_ID" \
    -d "client_secret=$FT_CLIENT_SECRET" \
    -d "scope=api_offresdemploiv2 o2dsoffre"
```

Etape 2, rechercher des offres (remplacer TOKEN par l'access_token obtenu) :

```bash
curl -s -i -X GET \
    "https://api.francetravail.io/partenaire/offresdemploi/v2/offres/search?motsCles=ACME,data%20scientist&range=0-149" \
    -H "Authorization: Bearer $TOKEN"
```

L'option `-i` permet de voir le header `Content-Range` et le code 206.

## 7. Implications pour notre client Rust

Contraintes projet : tous les appels externes en async avec timeout 3 secondes, degradation gracieuse, pas de secret dans les logs.

### Filtrage par entreprise : reponse a la question critique

On ne peut PAS filtrer par SIREN ni SIRET cote API. La strategie est donc :

1. Recuperer le nom et le SIRET du siege via l'API Sirene (deja faite en amont du pipeline).
2. Appeler France Travail avec `motsCles=<nom entreprise>`, eventuellement restreint par `departement` du siege pour reduire le bruit.
3. Filtrer cote client les `resultats` :
   - Match fort si `entreprise.siret` est present et egal (ou meme SIREN, 9 premiers chiffres) au SIRET cible.
   - Sinon match faible par normalisation du `entreprise.nom` (minuscules, sans accents, sans forme juridique type SAS / SARL).
4. Marquer le niveau de confiance du rattachement (fort via SIRET, faible via nom) car il influe sur la fiabilite du signal Talent.

La ligne 42 de `PUBLIC_DATA_SOURCES.md` (`GET /offres/search?entreprise=<siret>`) doit etre corrigee : ce parametre n'est pas confirme et tres probablement inexistant.

### Implementation suggeree

- Module `france_travail` avec un client porteur d'un cache de jeton.
- Gestion du jeton : stocker `access_token` et l'instant d'expiration (`now + expires_in - marge`). Renouveler avant expiration. Le jeton court (environ 25 min) impose ce cache pour eviter un appel token a chaque recherche.
- Deux hosts : constantes separees pour le host d'auth et le host de donnees.
- Acceptation des statuts : traiter `200` ET `206` comme succes. Tout autre code est une erreur a degrader gracieusement (enregistrer `null` dans l'enrichment, continuer le pipeline).
- Parser le header `Content-Range` pour le volume total d'offres (signal de volume) plutot que de se fier a `resultats.len()`.
- Desserialisation defensive : tous les champs optionnels en `Option<T>` (`siret`, `salaire`, `competences`, `description` notamment).
- Timeout 3 secondes sur chaque appel (token et recherche).
- Backoff sur `429`, mais comme on a un timeout global serre et une degradation gracieuse, un seul retry court suffit ; au dela on degrade.
- Secrets : ne jamais logger `client_secret` ni `access_token`. Logger uniquement le statut HTTP et le nombre de resultats.

### Signaux derives pour le scoring

- Volume total d'offres (header `Content-Range`) : proxy de dynamisme de recrutement.
- Presence d'offres data / ML / AI : matcher sur `intitule` et `description` les motifs data scientist, machine learning engineer, ml engineer, ai engineer, ingenieur data, mlops, llm, rag. Signal Talent fort.
- Mots-cles de maturite technique dans `description` : LLM, RAG, MLOps, vector database, fine-tuning, feature store. Signal Infrastructure / maturite.
- Fraicheur (`dateCreation` recente) : recrutement actif vs stagnation.
- Confiance du rattachement (SIRET vs nom) : module la ponderation du signal.

Ces signaux alimentent l'override jusqu'a 30 pour cent de l'auto-declaration Q7 (Talents) prevu dans SCORING.md.

## Sources

- https://francetravail.io/data/api/offres-emploi
- https://francetravail.io/produits-partages/catalogue/offres-emploi
- https://www.data.gouv.fr/dataservices/api-offres-demploi
- https://github.com/creach-t/job-search-france-travail-api
- https://github.com/etiennekintzler/api-offres-emploi
- https://pypi.org/project/api-offres-emploi/
- https://api.gouv.fr/producteurs/france-travail
- Test reel du endpoint token (reponse 400 invalid_client) effectue le 2026-05-30.
