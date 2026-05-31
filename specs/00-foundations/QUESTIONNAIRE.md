# Questionnaire

10 à 12 questions au total. Durée cible : 5 minutes. Pas de login.

L'utilisateur passe par 4 étapes :

```
ETAPE 1 : Identifier l'entreprise (1 champ)
   |
   | Auto-enrichissement (3 sec, en parallèle)
   v
ETAPE 2 : Confirmer les infos pré-remplies (3 questions)
   v
ETAPE 3 : Auto-évaluation des 6 dimensions (11 questions)
   v
ETAPE 4 : Votre premier cas d'usage AI (1 description + 3 questions)
   v
RESULTATS + PDF
```

## ETAPE 1 - Identification (1 champ)

Q0. **SIREN ou nom de l'entreprise**
- Champ texte avec autocomplete via API Recherche d'Entreprises.
- Déclenche l'enrichissement automatique en arrière-plan (INSEE, France Travail, GitHub, scraping site web).

## ETAPE 2 - Confirmation des données (3 questions)

Pré-remplies depuis l'enrichissement, l'utilisateur ajuste si besoin.

Q1. **Effectif de l'entreprise** (pré-rempli depuis tranche INSEE)
- < 10 / 10-49 / 50-249 / 250-999 / 1000-4999 / 5000+
- *Source : INSEE Sirene tranche d'effectif salarié.*

Q2. **Votre rôle dans l'entreprise**
- Dirigeant / DSI ou CTO / Métier (Marketing, Finance, RH...) / Data ou AI / Autre
- *Source : alimente la métrique "Gap perception" (étude Sopra Steria 2025).*

Q3. **Stade actuel d'adoption AI**
- Aucun projet AI / Quelques POCs en cours / 1 à 2 projets en production / AI intégré dans plusieurs processus / AI cœur de notre modèle
- *Source : niveaux 0 à 4 du AI-CAM (Bruton et al. 2023).*

## ETAPE 3 - Auto-évaluation 6 dimensions (11 questions)

Une à deux questions par dimension Cisco, plus 2 questions transverses. Format : slider 1 à 5 ou choix multiple illustré.

### Stratégie

Q4. **Existe-t-il une roadmap AI formalisée à 12 mois ?**
- Non, rien / En discussion / Document brouillon / Roadmap approuvée par la direction / Roadmap suivie au KPI
- *Justification : Cisco pilier Strategy, AlSheibani 2024 facteur "strategic alignment".*

### Données

Q5. **Qualité et accessibilité de vos données métier**
- Slider 1 à 5.
- 1 = données en silos, qualité incertaine. 5 = data warehouse unifié, gouvernance active, accès API.
- *Justification : Cisco pilier Data, Sadiq 2021.*

Q5b. **Gouvernance et documentation de vos données** (`q5b_data_gov`)
- Slider 1 à 5.
- 1 = inexistant (pas de catalogue, pas d'ownership). 5 = mature et généralisé (catalogage, ownership, documentation systématiques).
- Angle complémentaire à Q5 : Q5 mesure la qualité et l'accès, Q5b mesure le catalogage, l'ownership et la documentation.
- *Justification : Cisco pilier Data, Sadiq 2021 (data governance).*

### Infrastructure

Q6. **Quels éléments de socle technique avez-vous déjà en place ?** (`q6_stack`, dimension Infrastructure, cases à cocher, 5 options)
- Cloud (infrastructure scalable)
- API et services exposés
- Pipelines de données (ETL/ELT)
- Environnement ML ou MLOps
- Monitoring et observabilité
- Score proportionnel au nombre de cases cochées sur 5.
- *Justification : Cisco pilier Infrastructure. Cross-checké avec scraping site web.*

### Talents

Q7. **Compétences AI dans l'entreprise**
- Aucune / 1 à 2 personnes intéressées / Une équipe data ou BI / Des data scientists ou ML engineers / Une équipe AI dédiée
- *Justification : Cisco pilier Talent. Cross-checké avec offres France Travail et GitHub.*

Q7b. **Formation et montée en compétences AI** (`q7b_talent_training`)
- Slider 1 à 5.
- 1 = inexistant (aucune action de formation). 5 = mature et généralisé (parcours de formation continus, montée en compétences pilotée).
- Angle complémentaire à Q7 : Q7 mesure le stock de compétences, Q7b mesure la dynamique de formation.
- *Justification : Cisco pilier Talent, McClure & Gerdau 2025 (organizational learning).*

### Gouvernance

Q8. **Quels dispositifs de gouvernance AI avez-vous ?** (`q8_governance`, dimension Gouvernance, cases à cocher, 5 options)
- Charte ou politique d'usage de l'AI
- Référent ou DPO identifié
- Comité de pilotage ou d'éthique AI
- Inventaire ou registre des modèles et données
- Démarche de conformité (AI Act, NIST AI RMF)
- Score proportionnel au nombre de cases cochées sur 5. La Gouvernance n'ayant aucun signal externe, c'est la seule source de cette dimension.
- *Justification : MITRE Ethics pillar, NIST AI RMF Govern.*

### Culture

Q9. **Adoption au quotidien**
- Slider 1 à 5.
- 1 = peu d'enthousiasme, scepticisme. 5 = expérimentation encouragée, formations régulières, AI utilisée par >50% des employés au quotidien.
- *Justification : Hradecky 2023 sociotechnique, McClure & Gerdau 2025 organizational learning.*

Q9b. **Soutien visible de la direction à l'AI** (`q9b_culture_exec`)
- Slider 1 à 5.
- 1 = inexistant (aucun sponsorship visible). 5 = mature et généralisé (direction sponsor active et visible de l'AI).
- Angle complémentaire à Q9 : Q9 mesure l'adoption terrain, Q9b mesure le sponsorship culturel descendant.
- *Justification : Cisco pilier Culture, Hradecky 2023 (sociotechnique).*

### Transverses

Q10. **Budget AI sur les 12 prochains mois**
- 0 / < 50k€ / 50k à 250k€ / 250k à 1M€ / > 1M€
- *Justification : signal d'engagement direction.*

Q11. **Principal obstacle perçu** (`q11_obstacle`, 1 seul choix)
- Manque de cas d'usage clairs (`cas_usage`)
- Manque de compétences internes (`competences`)
- Données insuffisantes ou de mauvaise qualité (`donnees`)
- Budget (`budget`)
- Risque réglementaire ou conformité (`conformite`)
- Résistance interne au changement (`culture`)
- Question transverse : la réponse est persistée dans `answers` pour le questionnaire invité étendu et d'éventuels signaux, mais n'entre pas dans le calcul des 6 dimensions.
- *Justification : AlSheibani 2024, top blockers identifiés.*

## ETAPE 4 - Votre premier cas d'usage (1 + 3 questions)

C'est notre différenciateur. Au lieu d'un score abstrait, on évalue la faisabilité d'UN use case concret.

Q12. **Décrivez en 2 phrases votre cas d'usage AI prioritaire**
- Champ texte libre. Exemples placeholder : "Automatiser la rédaction de réponses aux emails clients de niveau 1", "Détecter les défauts produits sur la chaîne d'assemblage", "Personnaliser les recommandations produits sur notre site e-commerce".
- L'app utilise un classifier interne pour catégoriser (génératif / vision / prédiction / recommandation / classification / agent).
- *Justification : Schaefer 2024 équifinalité, McClure & Gerdau 2025.*

Q13. **Données nécessaires pour ce use case**
- Nous les avons et elles sont propres
- Nous les avons mais à nettoyer
- Nous les avons partiellement
- Nous devons les collecter
- *Justification : facteur d'échec #1 selon Virtasant 2025.*

Q14. **Sponsor business identifié pour ce use case**
- Oui, un membre du COMEX porte le projet
- Oui, un directeur métier
- Pas encore mais en discussion
- Non
- *Justification : McClure & Gerdau 2025, sponsorship comme facteur clé.*

Q15. **Horizon souhaité de mise en production**
- < 3 mois / 3 à 6 mois / 6 à 12 mois / > 12 mois / Non défini
- *Sert au plan d'action 30-60-90 jours.*

## Notes UX

- Une question par écran sur mobile, regroupées par dimension sur desktop.
- Barre de progression continue (0 à 100%).
- Sauvegarde automatique après chaque question dans la session (SQLite).
- L'utilisateur peut revenir en arrière.
- Pas de validation bloquante, on accepte les réponses partielles (NULL = pénalité légère dans le score).

## Mapping vers les sources

| Question | Pilier Cisco | Source académique |
|---|---|---|
| Q1 | Démographie | INSEE Sirene |
| Q2 | Démographie | Sopra Steria 2025 (gap perception) |
| Q3 | Strategy | AI-CAM Bruton 2023 |
| Q4 | Strategy | Cisco + AlSheibani 2024 |
| Q5 | Data | Cisco + Sadiq 2021 |
| Q5b | Data | Cisco + Sadiq 2021 (data governance) |
| Q6 | Infrastructure | Cisco |
| Q7 | Talent | Cisco + signaux France Travail |
| Q7b | Talent | Cisco + McClure & Gerdau 2025 (organizational learning) |
| Q8 | Governance | NIST AI RMF + MITRE Ethics |
| Q9 | Culture | Hradecky 2023 + McClure 2025 |
| Q9b | Culture | Cisco + Hradecky 2023 (sociotechnique) |
| Q10 | Transverse | AlSheibani 2024 |
| Q11 | Transverse | AlSheibani 2024 |
| Q12-15 | Use case | Schaefer 2024 + McClure 2025 |
