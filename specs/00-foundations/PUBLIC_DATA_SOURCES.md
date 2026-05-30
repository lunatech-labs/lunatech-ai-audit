# Sources de données publiques

Toutes gratuites. Certaines demandent une clé optionnelle pour de meilleurs quotas. Tous les appels sont parallélisés avec un timeout de 3 secondes et une dégradation gracieuse en cas d'échec.

## 1. API Sirene (INSEE) - obligatoire

- **URL** : `https://api.insee.fr/api-sirene/3.11`
- **Auth** : clé optionnelle gratuite via https://portail-api.insee.fr (quota augmenté).
- **Usage** : à partir d'un SIREN ou d'un nom, on récupère raison sociale, code NAF (secteur), tranche d'effectif, date de création, adresse siège, état administratif.
- **Endpoint utilisé** : `GET /siret?q=siren:XXXXXXXXX`
- **Signaux dérivés** :
  - Secteur (code NAF section A-U) → utilisé pour le benchmark sectoriel
  - Taille (tranche INSEE) → pré-remplit Q1
  - Âge entreprise → influence le score de maturité organisationnelle

## 2. API Recherche d'Entreprises (data.gouv.fr) - obligatoire

- **URL** : `https://recherche-entreprises.api.gouv.fr`
- **Auth** : aucune.
- **Usage** : recherche fulltext pour l'autocomplete sur le nom d'entreprise. Renvoie aussi dirigeants et données financières simplifiées.
- **Endpoint** : `GET /search?q=<nom>`
- **Signaux dérivés** : dirigeants identifiés, CA si publié.

## 3. API Annuaire des Entreprises - utile

- **URL** : `https://annuaire-entreprises.data.gouv.fr/api`
- **Auth** : aucune.
- **Usage** : agrège plusieurs sources publiques (INPI, BODACC, RNE). Pratique en fallback si Sirene est rate-limited.

## 4. BODACC (Bulletin Officiel des Annonces) - signal

- **URL** : `https://bodacc-datadila.opendatasoft.com/api/records/1.0`
- **Auth** : aucune.
- **Usage** : annonces légales, modifications de capital, procédures collectives.
- **Signaux dérivés** : santé financière (procédures = signal négatif), levées de fonds récentes (signal positif d'investissement).

## 5. France Travail - signal fort AI

- **URL** : `https://api.francetravail.io/partenaire/offresdemploi/v2`
- **Auth** : OAuth client credentials (gratuit sur https://francetravail.io).
- **Usage** : offres d'emploi publiées par l'entreprise.
- **Endpoint** : `GET /offres/search?motsCles=<nom>&range=0-149`. L'API n'expose aucun filtre par SIRET ou SIREN en requête : on recherche par nom puis on rattache les offres à l'entreprise côté client via `entreprise.siret` dans la réponse, avec repli sur le nom normalisé. Voir `specs/00-foundations/api-research/france-travail.md`.
- **Signaux dérivés** (cœur de notre triangulation) :
  - Postes "data scientist", "ML engineer", "AI engineer" actifs ou récents → talent réel
  - Postes mentionnant "LLM", "RAG", "MLOps" → maturité tech
  - Volume total d'offres → croissance / dynamisme
  - Période sans recrutement data → signal de stagnation
- **Pondération** : ces signaux peuvent override jusqu'à 30% l'auto-déclaration Q7 (Talents).

## 6. GitHub API - signal culture tech

- **URL** : `https://api.github.com`
- **Auth** : token personnel optionnel (rate limit passe de 60 à 5000 req/h).
- **Usage** : recherche d'une organisation GitHub correspondant au nom de l'entreprise.
- **Endpoints** :
  - `GET /search/users?q=<nom>+type:org`
  - `GET /orgs/<org>/repos`
- **Signaux dérivés** :
  - Existence d'une org publique → culture open source
  - Nombre de repos publics
  - Langages utilisés (Python = signal AI/data, Rust/Go = maturité ingé)
  - Date du dernier commit (activité)
  - Présence de repos mentionnant "ml", "ai", "llm", "data" dans le nom ou description

## 7. INPI (marques et brevets) - signal innovation

- **URL** : `https://data.inpi.fr/api`
- **Auth** : enregistrement gratuit.
- **Usage** : marques déposées, brevets.
- **Signaux dérivés** : brevets récents mentionnant "intelligence artificielle", "machine learning" = signal fort de R&D AI.

## 8. Scraping du site web entreprise - signal stack

- **URL** : site web officiel de l'entreprise (obtenu via Sirene + heuristiques).
- **Auth** : aucune, on respecte robots.txt.
- **Usage** : récupération HTML + headers HTTP pour deviner la stack.
- **Implementation** : `reqwest` + `scraper` crate.
- **Signaux dérivés** :
  - Headers serveur (X-Powered-By, Server) → tech backend
  - Présence de balises script référençant frameworks (React, Vue, Angular, htmx)
  - Présence de chatbots AI sur le site
  - Pages "Carrières", "Blog", "Tech" → maturité communication tech
  - Mots-clés "AI", "intelligence artificielle", "machine learning" dans le contenu → positionnement
- **Limites** : on coupe au bout de 2 secondes et on respecte robots.txt.

## Sources optionnelles V2

- **archive.org** : historique du site web (évolution stack dans le temps).
- **Common Crawl** : indexation web.
- **LinkedIn** : pas d'API publique, on évite (TOS).
- **Pappers.fr API** : freemium, données financières détaillées.
- **Crunchbase** : payant, levées de fonds internationales.

## Synthèse des signaux dans le scoring

| Source | Pilier impacté | Poids dans la dimension |
|---|---|---|
| INSEE Sirene | Profil / Stratégie | 100% (donnée structurelle) |
| France Travail | Talent + Stratégie | jusqu'à 30% override de l'auto-déclaration |
| GitHub | Culture + Infrastructure | jusqu'à 20% override |
| BODACC | Stratégie (santé) | informatif (drapeau) |
| INPI | Stratégie (innovation) | jusqu'à 10% bonus |
| Site web scrap | Infrastructure + Culture | jusqu'à 15% override |

Voir SCORING.md pour la formule complète.
