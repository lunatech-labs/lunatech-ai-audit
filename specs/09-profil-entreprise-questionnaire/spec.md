# Spec : Profil entreprise à l'étape de confirmation du questionnaire

**ID** : 09-profil-entreprise-questionnaire
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

Dès qu'un utilisateur lance un audit à partir d'un SIREN ou d'un nom d'entreprise, le produit enrichit automatiquement le dossier via plusieurs APIs publiques, puis persiste le résultat. Ces données comprennent la raison sociale, le code de secteur, la tranche d'effectif, l'année de création, l'adresse, et des signaux complémentaires comme une organisation GitHub publique ou un site web détecté.

Cet enrichissement est l'un des différenciateurs annoncés du produit : l'utilisateur ne repart pas d'une page blanche, le travail est déjà fait pour lui. Pourtant, à l'étape où l'utilisateur confirme les informations de son entreprise, rien de tout cela n'est montré. L'étape n'affiche que le nom de l'entreprise et propose une question de taille avec des options vides, sans pré-remplissage. L'utilisateur ne voit donc pas ce que Lunatech a trouvé et doit saisir manuellement une information déjà connue.

Cette spec concerne l'équipe produit, l'ingénieur qui pilotera l'étape de confirmation, et la promesse faite à l'utilisateur dès le début du parcours.

Note de numérotation à lever d'emblée. La spec fondatrice `specs/00-foundations/QUESTIONNAIRE.md` décrit un parcours en 4 étapes et nomme "étape 2" la confirmation des données pré-remplies. Le code actuel implémente un parcours en 3 étapes, où l'étape 1 porte la confirmation de l'entreprise avec la question de taille, le rôle et le stade d'adoption. La cible de cette spec est l'étape de confirmation, c'est à dire celle qui porte la question de taille, quel que soit son numéro d'affichage. La spec ne tranche pas la renumérotation, elle vise la fonction de confirmation.

## Problème

L'enrichissement automatique produit de la valeur invisible. Le blob enrichi est collecté et persisté à la création de l'audit, mais l'étape de confirmation ne le lit jamais. Quatre manques concrets :

1. **Aucune restitution de ce qui a été trouvé.** L'utilisateur arrive à l'étape de confirmation sans voir la raison sociale, le secteur, la taille, l'année de création ni l'adresse que le produit a déjà identifiés.
2. **Pas de confirmation possible.** Comme rien n'est affiché, l'utilisateur ne peut ni valider ni corriger ce que Lunatech a trouvé. La promesse de pré-remplissage n'est pas tenue.
3. **Question de taille non pré-remplie.** La question de l'effectif propose des options figées et part vide, alors que la tranche d'effectif INSEE est déjà connue. La fondation `QUESTIONNAIRE.md` prévoit ce pré-remplissage depuis la tranche INSEE, intention jamais réalisée.
4. **Perte de confiance.** Un dirigeant qui ne voit aucune donnée objective sur son entreprise peut douter du sérieux de l'audit avant même de répondre.

## Solution proposée

L'étape de confirmation gagne un encart "profil entreprise" qui restitue à l'utilisateur ce que l'enrichissement a déjà trouvé, et la question de taille est pré-remplie à partir de la tranche d'effectif INSEE. Exprimé en termes utilisateur :

- À l'étape de confirmation, un encart sobre présente le profil de l'entreprise : raison sociale, SIREN, secteur en libellé lisible, taille ou effectif, année de création, et adresse si elle est disponible.
- Si des signaux complémentaires sont disponibles et pertinents, l'encart peut les mentionner en lecture seule, par exemple la présence d'une organisation GitHub publique ou un site web détecté. Ces signaux restent secondaires et l'encart reste sobre.
- La question de taille est pré-remplie à partir de la tranche d'effectif INSEE. L'utilisateur peut la corriger librement, le pré-remplissage est une aide, pas un verrou.
- La dégradation est stricte. Si une source a échoué ou si un champ manque, l'encart affiche seulement ce qui est disponible, sans bloc vide, sans valeur fantôme et sans message d'erreur. Si la tranche d'effectif manque, la question de taille reste utilisable sans pré-remplissage.
- L'encart respecte le bilinguisme du produit, français par défaut et anglais supporté, ainsi que le design system existant. Aucun em dash, aucun emoji.

La donnée affichée provient exclusivement du blob d'enrichissement déjà stocké pour l'audit. Cette spec n'autorise aucun nouvel appel réseau et ne réinterroge aucune API. Le choix de la dérivation des libellés, du placement précis de l'encart et de la correspondance entre la tranche INSEE et les options de la question relèvent de la phase plan.

## User stories

1. En tant que **utilisateur qui démarre un audit**, je veux **voir le profil que Lunatech a trouvé sur mon entreprise avant de répondre**, pour **confirmer en un coup d'oeil que c'est bien la bonne entreprise**.
2. En tant que **utilisateur**, je veux **corriger une information du profil si elle est inexacte**, pour **que la suite de l'audit s'appuie sur des données justes**.
3. En tant que **dirigeant**, je veux **voir des données objectives issues de sources publiques dès le début**, pour **avoir confiance dans le sérieux de la démarche**.
4. En tant que **utilisateur pressé**, je veux **que la question de taille soit déjà remplie depuis l'effectif connu**, pour **gagner du temps et ne saisir que ce qui est nécessaire**.
5. En tant que **utilisateur dont l'entreprise est peu présente dans les sources publiques**, je veux **que l'étape reste claire et utilisable même si peu de données ont été trouvées**, pour **ne pas être bloqué ni induit en erreur**.

## Acceptance criteria

1. À l'étape de confirmation d'un audit dont l'enrichissement a réussi, un encart profil entreprise s'affiche et présente la raison sociale, le SIREN, le secteur en libellé lisible, la taille ou l'effectif, l'année de création, et l'adresse si elle est disponible.
2. Quand des signaux complémentaires sont disponibles, l'encart peut mentionner en lecture seule la présence d'une organisation GitHub publique et un site web détecté, de façon secondaire et sans alourdir l'encart.
3. La question de taille est pré-remplie à partir de la tranche d'effectif INSEE de l'audit, et l'utilisateur peut la modifier avant de soumettre.
4. Pour un audit dont l'enrichissement a partiellement échoué ou dont certains champs manquent, l'encart affiche uniquement les champs disponibles, sans bloc vide, sans valeur factice et sans message d'erreur.
5. Quand la tranche d'effectif INSEE est absente, la question de taille reste affichée et utilisable, sans option pré-sélectionnée, et la soumission fonctionne normalement.
6. Les données affichées proviennent du blob d'enrichissement déjà persisté pour l'audit. Aucun appel réseau supplémentaire n'est déclenché par l'affichage de l'étape.
7. L'encart et la question s'affichent correctement en français par défaut et en anglais, conformément au bilinguisme du produit, et respectent le design system existant.
8. Aucun texte affiché ne contient d'em dash ni d'emoji.
9. Aucune régression sur la soumission des réponses du questionnaire ni sur le passage à l'étape suivante, y compris pour l'audit de démonstration.

## Hors scope

- Enrichissement des champs entreprise du rapport PDF, couvert par la spec soeur `specs/10-champs-entreprise-rapport/spec.md`.
- Section provenance des données du rapport PDF, couverte par `specs/06-rapport-provenance-donnees/spec.md`. La présente spec concerne uniquement l'étape de confirmation du questionnaire, pas le rapport.
- Modification du contenu, de l'ordre ou des options des questions elles-mêmes, au delà du pré-remplissage de la question de taille.
- Tout nouvel appel réseau ou réinterrogation d'une API publique. L'affichage lit uniquement le blob d'enrichissement déjà stocké.
- Renumérotation des étapes du questionnaire ou réalignement du code sur les 4 étapes de `QUESTIONNAIRE.md`.

## Risques et questions ouvertes

- **Risque** : afficher des données issues du scraping pourrait exposer des informations sensibles ou non vérifiées. | Mitigation : limiter l'encart aux champs fiables et vérifiés, et borner les signaux complémentaires à des constats factuels en lecture seule. Cadrage des champs retenus en phase plan.
- **Risque** : incohérence possible entre la colonne de tranche d'effectif persistée et le contenu du blob d'enrichissement. | Mitigation : définir en phase plan la source de vérité unique pour la taille affichée et le pré-remplissage.
- **Question** : la correspondance entre les codes de tranche d'effectif INSEE et les options de la question de taille n'est pas triviale. | Décision attendue : phase plan, qui définit la table de correspondance et le comportement quand aucune option ne correspond.
- **Question** : faut-il afficher un indicateur visuel quand un champ a été pré-rempli automatiquement, pour distinguer une saisie utilisateur d'une donnée enrichie ? | Décision attendue : phase plan.

## Références

- `specs/00-foundations/QUESTIONNAIRE.md` : étapes du parcours, question de taille à pré-remplir depuis la tranche INSEE, mapping vers les sources.
- `specs/00-foundations/PUBLIC_DATA_SOURCES.md` : sources publiques et signaux dérivés disponibles dans le blob d'enrichissement.
- `specs/00-foundations/DESIGN_SYSTEM.md` : thème et composants à respecter pour l'encart.
- `src/routes/questionnaire.rs` : étape de confirmation actuelle, qui ne lit que le nom de l'entreprise.
- `src/routes/enrich.rs` : composition du blob d'enrichissement persisté, clés et colonnes disponibles.
- `templates/questionnaire.html` : template de l'étape, sans affichage de profil ni pré-remplissage aujourd'hui.
- `specs/10-champs-entreprise-rapport/spec.md` : spec soeur côté rapport, à ne pas confondre avec cette spec.
- `CLAUDE.md` : dégradation gracieuse, bilinguisme, pas d'em dash, pas d'emoji.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code une fois cette spec relue et validée.
