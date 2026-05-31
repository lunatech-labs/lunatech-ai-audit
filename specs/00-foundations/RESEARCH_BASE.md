# Base de recherche académique et industrielle

Cette page liste les sources qui fondent la méthodologie de l'outil. Elles sont citées dans le PDF généré (section "Méthodologie & sources") pour donner de la crédibilité au livrable client.

## Standards et frameworks industriels de référence

### NIST AI RMF (Risk Management Framework)
- Fonctions : Govern, Map, Measure, Manage.
- Usage dans l'outil : structure la dimension Gouvernance et alimente le plan d'action 30-60-90.

### Cisco AI Readiness Index
- 6 piliers : Strategy, Infrastructure, Data, Governance, Talent, Culture.
- 49 indicateurs, 4 niveaux de maturité.
- URL : https://www.cisco.com/c/m/en_us/solutions/ai/readiness-index/methodology.html
- Usage dans l'outil : référentiel des 6 dimensions de scoring.

### Gartner AI Maturity Model
- 7 piliers propriétaires.
- Usage : citation secondaire pour comparaison.

### MITRE AI Maturity Model
- 6 piliers, ajout explicite d'une dimension Éthique.
- Usage : alimente la dimension Gouvernance et Éthique.

## Papiers académiques fondateurs (cités dans le rapport)

### 1. Sadiq et al. (2021) - Systematic literature review
- **Titre** : Artificial intelligence maturity model: a systematic literature review.
- **Journal** : PeerJ Computer Science.
- **URL** : https://peerj.com/articles/cs-661/
- **Apport** : la revue systématique de référence. Fonde le choix d'utiliser un modèle multi-pilier.

### 2. Bruton et al. (2023) - AI-CAM
- **Titre** : Towards a Capability Assessment Model for the Comprehension and Adoption of AI in Organisations.
- **Source** : arXiv 2305.15922.
- **URL** : https://arxiv.org/abs/2305.15922
- **Apport** : modèle à 5 niveaux de maturité (0 ad-hoc, 1 initial, 2 reproductible, 3 défini, 4 optimisé). Adopté pour notre scoring.

### 3. Schaefer et al. (2024) - AI diffusion et équifinalité
- **Titre** : Understanding Artificial Intelligence Diffusion through an AI Capability Maturity Model.
- **Journal** : Information Systems Frontiers, Springer.
- **URL** : https://link.springer.com/article/10.1007/s10796-024-10528-4
- **Apport** : démontre l'équifinalité. Il n'existe pas un seul chemin vers la maturité AI. Justifie notre approche use-case-first plutôt qu'une grille de maturité universelle.

### 4. Hradecky et al. (2023) - Perspective sociotechnique
- **Titre** : A sociotechnical perspective for responsible AI maturity models.
- **Journal** : ScienceDirect.
- **URL** : https://www.sciencedirect.com/science/article/pii/S266709682300040X
- **Apport** : mixed-method sur 1451 papiers. Apporte la dimension humain-tech-processus, intégrée à notre pilier Culture.

### 5. AlSheibani et al. (2024) - Facteurs d'AI readiness
- **Titre** : Factors influencing readiness for artificial intelligence: a systematic literature review.
- **Journal** : ScienceDirect.
- **URL** : https://www.sciencedirect.com/science/article/pii/S2666764924000511
- **Apport** : analyse de 52 études. Source directe des facteurs mesurés par nos signaux externes et nos questions.

### 6. Making Sense of AI Limitations (2025)
- **Source** : arXiv 2502.15870.
- **URL** : https://arxiv.org/abs/2502.15870
- **Apport** : démontre empiriquement le rôle de la perception individuelle. Justifie notre triangulation signaux externes + déclaratif + cas d'usage.

### 7. McClure & Gerdau (2025) - Orchestration Maturity Framework
- **Titre** : Why AI Readiness Is An Organizational Learning Problem, Not A Technology Purchase.
- **Source** : SSRN.
- **URL** : https://papers.ssrn.com/sol3/papers.cfm?abstract_id=6600899
- **Apport** : titre = thèse de notre outil. Le readiness est un problème d'apprentissage organisationnel, pas un achat de techno. Cadre notre plan d'action 30-60-90 axé apprentissage.

### 8. AI Maturity in SMEs (arXiv 2603.08728)
- **URL** : https://arxiv.org/abs/2603.08728
- **Apport** : cadre PME, non linéaire, intégré dans l'écosystème. Référence principale quand le client Lunatech est une PME.

## Études quantitatives utilisées pour le benchmarking

### Sopra Steria 2025
- 200 dirigeants UK interrogés.
- Constat : gap perception de 21 points entre dirigeants (65% positifs) et managers intermédiaires (44%).
- Usage : alimente la métrique "Gap perception vs réalité" du rapport.
- Source : https://www.digit.fyi/uk-ai-readiness/

### METR Randomized Controlled Trial 2025
- Becker, Rush, Barnes, Rein, 2025, "Measuring the Impact of Early-2025 AI on Experienced Open-Source Developer Productivity".
- Développeurs open source pensaient être +20% plus rapides avec AI, mesurés à -19%.
- Gap de 40 points.
- URL : https://arxiv.org/abs/2507.09089
- Billet officiel : https://metr.org/blog/2025-07-10-early-2025-ai-experienced-os-dev-study/
- Usage : argumentaire dans le rapport (section Gap de perception, AC 24) pour expliquer pourquoi la triangulation est essentielle.

### Virtasant - 70% of AI Projects Fail
- URL : https://www.virtasant.com/ai-today/ai-readiness-assessment
- Usage : citation d'ouverture du rapport.

## Cartographie des questions vs sources

Voir QUESTIONNAIRE.md. Chaque question fait référence à la source académique ou industrielle qui la justifie.

## Notes d'usage

- Toutes les sources sont citées avec auteur + année dans le corps du rapport.
- La page "Sources" du PDF liste les URLs cliquables.
- Pas de citation académique sans avoir lu au moins l'abstract pour s'assurer du contexte.
