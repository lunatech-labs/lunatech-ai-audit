---
description: Génère plan.md (architecture technique) à partir de la spec courante.
argument-hint: [numéro-de-spec optionnel, sinon prend la plus récente]
---

L'utilisateur veut un plan technique. Argument optionnel : $ARGUMENTS

Étapes :

1. Identifie la spec cible :
   - Si l'argument contient un numéro (ex : "03"), prends `specs/03-*/spec.md`.
   - Sinon, prends la spec la plus récente (NN le plus élevé) qui n'a pas encore de `plan.md`.
2. Lis cette `spec.md` et `CLAUDE.md`.
3. Si la spec implique une API externe non encore documentée, propose à l'utilisateur de lancer `/research <api>` d'abord. S'il accepte, délègue à `api-researcher` avant le plan.
4. Délègue à `rust-architect` (Task tool, subagent_type rust-architect) en lui passant :
   - Le chemin de la spec.
   - Les fondations à consulter.
5. À la fin, affiche un résumé en 5 lignes max et propose `/tasks` comme étape suivante.
