---
description: Documente une API publique avant de coder son client. Usage : /research <nom-api>
argument-hint: <api>
---

API à rechercher : $ARGUMENTS

Étapes :

1. Si aucun argument, demande quelle API.
2. Délègue à `api-researcher` (Task tool, subagent_type api-researcher) avec l'API en question.
3. À la fin, affiche un résumé en 5 lignes des découvertes clés (auth, endpoints utiles, pièges) et propose la suite logique :
   - Si on est dans le contexte d'une spec en cours : reprendre `/plan` avec la doc API à jour.
   - Sinon : créer une nouvelle spec avec `/specify` pour utiliser cette API.
