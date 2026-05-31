# Spec : Désambiguïsation d'entreprise à la recherche par nom

**ID** : 12-desambiguisation-entreprise
**Auteur** : Nicolas
**Date** : 2026-05-31
**Statut** : draft

## Contexte

L'audit démarre depuis la page d'accueil par un champ unique "SIREN ou nom (ex : Lunatech)". Tout dirigeant ou décideur qui découvre l'outil tape le plus souvent un nom, pas un identifiant. Aujourd'hui, quand plusieurs entités juridiques portent ce nom, l'outil retient en silence la première correspondance renvoyée par l'API publique. L'utilisateur n'a aucun moyen de vérifier ni de corriger ce choix. Comme l'audit qui suit, l'enrichissement de données et le rapport PDF reposent entièrement sur cette identification initiale, une erreur ici fausse tout le reste.

Ce besoin arrive maintenant car l'outil est offert aux clients de Lunatech et doit inspirer confiance dès la première seconde. Un dirigeant de grand groupe qui tape le nom de son entreprise et tombe sur une filiale régionale ou une holding qui n'est pas la sienne perd immédiatement confiance dans la suite.

## Problème

À la saisie d'un nom, l'outil prend la première entreprise retournée par la recherche sans laisser le choix. Pour un nom porté par plusieurs entités juridiques homonymes, par exemple plusieurs structures "Carrefour" entre holding, entités régionales et franchises, chacune a un SIREN, une adresse de siège et une activité différents. L'utilisateur ne peut ni voir les autres correspondances, ni sélectionner la bonne. Le résultat possible est un audit mené sur la mauvaise entité, sans aucun signal d'erreur pour l'utilisateur.

Deuxième manque : même une fois la bonne entité juridique identifiée, une entreprise peut compter plusieurs établissements actifs à des adresses différentes. L'utilisateur ne peut pas indiquer lequel sert de contexte (adresse en en-tête de rapport, signaux locaux éventuels).

## Solution proposée

On insère une étape de confirmation entre la saisie et le lancement de l'audit, uniquement quand c'est utile.

Quand l'utilisateur tape un nom et que la recherche renvoie plusieurs entités juridiques, on affiche une page de sélection. Chaque correspondance y est présentée de façon lisible avec sa raison sociale ou son nom complet, son SIREN, l'adresse de son siège et son activité (libellé NAF). L'utilisateur choisit l'entité qui est la sienne, puis l'audit démarre sur ce SIREN.

Quand la recherche ne renvoie qu'une seule entité, ou quand l'utilisateur a saisi directement un SIREN, on enchaîne sans cette page. Le chemin direct existant reste inchangé.

Après le choix de l'entité, si celle-ci compte plusieurs établissements actifs, on propose un second choix, celui de l'établissement précis identifié par son SIRET et son adresse. L'audit évalue toujours l'entité juridique au niveau du SIREN. Le choix de l'établissement sert uniquement à fixer l'établissement et l'adresse de contexte. Si l'entité n'a qu'un seul établissement actif, ce second choix n'apparaît pas.

L'objectif reste zéro friction : pas de compte, pas d'étape inutile, et la confirmation n'est demandée que lorsqu'une ambiguïté réelle existe.

## User stories

1. En tant que **dirigeant qui tape le nom de son entreprise**, je veux **voir les entités juridiques qui correspondent et choisir la mienne**, pour **être sûr que l'audit porte bien sur mon entreprise**.
2. En tant qu'**utilisateur d'une entreprise au nom unique**, je veux **que l'audit démarre directement sans étape de choix**, pour **ne pas perdre de temps quand il n'y a aucune ambiguïté**.
3. En tant qu'**utilisateur qui connaît son SIREN**, je veux **le saisir et démarrer sans passer par une page de sélection**, pour **aller au plus vite**.
4. En tant que **responsable d'un groupe à plusieurs établissements**, je veux **désigner l'établissement de contexte après avoir choisi mon entité**, pour **que le rapport porte la bonne adresse**.
5. En tant qu'**utilisateur qui se trompe de nom ou tape un terme trop vague**, je veux **un message clair quand rien ne correspond et une invitation à reformuler**, pour **corriger sans me sentir bloqué**.
6. En tant qu'**utilisateur dont la recherche tombe pendant une panne d'API**, je veux **un message compréhensible plutôt qu'une page d'erreur brute**, pour **comprendre que le souci est temporaire et réessayer**.

## Acceptance criteria

1. Quand l'utilisateur saisit 9 chiffres, l'entrée est traitée comme un SIREN, l'entité est identifiée directement et aucune page de sélection d'entité n'est affichée.
2. Quand l'utilisateur saisit 14 chiffres, l'entrée est traitée comme un SIRET. L'établissement et son entité sont identifiés directement, sans page de sélection d'entité ni d'établissement, et l'établissement saisi devient l'établissement de contexte.
3. Quand l'utilisateur saisit un texte qui n'est ni 9 ni 14 chiffres, l'entrée est traitée comme un nom et déclenche une recherche par nom.
4. Quand la recherche par nom renvoie plusieurs entités juridiques, une page de sélection s'affiche listant les correspondances, chacune montrant nom complet ou raison sociale, SIREN, adresse du siège et activité (libellé NAF).
5. Quand l'utilisateur choisit une entité dans la page de sélection, l'audit lancé porte sur le SIREN de l'entité choisie, et non sur une autre correspondance.
6. Quand la recherche par nom renvoie exactement une entité, aucune page de sélection d'entité ne s'affiche et l'audit enchaîne directement sur cette entité.
7. Quand la recherche par nom ne renvoie aucune entité, un message clair indique l'absence de résultat et invite à reformuler, sans page d'erreur brute et sans démarrage d'audit.
8. Quand la recherche par nom renvoie un nombre élevé de correspondances, la page de sélection en affiche au plus une borne fixée et signale que la liste est tronquée en invitant à préciser la recherche.
9. Quand l'entité choisie ou identifiée compte plusieurs établissements actifs, une page de sélection d'établissement s'affiche, chaque établissement montrant son SIRET et son adresse.
10. Quand l'utilisateur choisit un établissement, l'audit reste évalué au niveau du SIREN de l'entité, et l'établissement choisi est retenu comme établissement et adresse de contexte.
11. Quand l'entité ne compte qu'un seul établissement actif, aucune page de sélection d'établissement ne s'affiche et l'établissement unique est retenu comme contexte.
12. Quand l'API d'identification est indisponible ou dépasse le délai de trois secondes, l'utilisateur voit un message compréhensible l'invitant à réessayer, l'application ne plante pas, et aucun audit n'est créé sur des données partielles.
13. Le chemin où l'utilisateur saisit directement un SIREN aboutit au même résultat d'identification qu'avant cette spec, sans régression observable.
14. Les pages de sélection d'entité et d'établissement respectent le thème ivoire et bordeaux, présentent les correspondances dans des éléments lisibles et accessibles plutôt qu'une liste HTML brute, et restent navigables au clavier avec un état de focus visible.
15. Tous les libellés affichés existent en français par défaut avec les accents corrects, sans em dash et sans emoji, le rendu restant épinglé en français comme pour les specs 02 et 03.

## Hors scope

- La modification de la méthodologie de scoring ou des dimensions. L'audit continue d'être évalué au niveau du SIREN.
- L'autocomplete en temps réel pendant la frappe dans le champ de la page d'accueil. Cette spec ne traite que la confirmation après envoi.
- L'ajout de nouvelles sources de données d'enrichissement. On réutilise les sources existantes.
- L'activation effective de l'affichage anglais. Le rendu reste épinglé en français, l'anglais reste préparé mais non exposé, cohérent avec les specs 02 et 03.
- La gestion d'entités non françaises ou de toute identification hors du périmètre des APIs publiques actuelles.
- L'utilisation des établissements pour autre chose que le contexte d'en-tête et d'éventuels signaux locaux. Aucun calcul de score par établissement.
- La persistance d'un historique des choix de désambiguïsation de l'utilisateur.

## Risques et questions ouvertes

- **Risque** : la liste des établissements d'une entité n'est peut être pas disponible dans la réponse de recherche utilisée aujourd'hui et pourrait demander une source ou un appel dédié. | Mitigation : confirmer en phase plan la disponibilité du champ établissements via l'API Recherche d'Entreprises ou une source complémentaire, en se référant à `specs/00-foundations/PUBLIC_DATA_SOURCES.md`, et prévoir une dégradation gracieuse si l'établissement précis n'est pas récupérable.
- **Risque** : un nom très courant renvoie trop de correspondances pour une page lisible. | Mitigation : borne d'affichage avec invitation à préciser, critère 8.
- **Question** : quelle est la borne d'affichage exacte des correspondances et le tri par défaut, par pertinence, par taille ou par activité. | Décision attendue : à trancher en phase plan, en gardant la lisibilité comme priorité.
- **Question** : comment distinguer de façon fiable un établissement actif d'un établissement fermé pour ne proposer que les actifs. | Décision attendue : à préciser en phase plan selon les champs disponibles des sources.
- **Question** : faut il conserver l'établissement de contexte dans le même enregistrement d'audit que le SIREN, sachant que le modèle de données actuel porte un seul siren et une seule company. | Décision attendue : à cadrer en phase plan, sans changer le niveau d'évaluation au SIREN.

## Références

- `specs/00-foundations/ARCHITECTURE.md` : flux utilisateur, modèle de données et table assessment.
- `specs/00-foundations/PUBLIC_DATA_SOURCES.md` : API Recherche d'Entreprises et API Sirene, champs entité et établissements disponibles.
- `specs/00-foundations/DESIGN_SYSTEM.md` : thème ivoire et bordeaux, composants, accessibilité.
- `specs/02-multi-respondent/spec.md` et `specs/03-rapport-pdf-client/spec.md` : rendu épinglé en français, anglais préparé mais non exposé.
- État réel du code à faire évoluer : `src/routes/enrich.rs`, `src/enrichment/recherche_entreprises.rs`, `templates/home.html`.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code.
