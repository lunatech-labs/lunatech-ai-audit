---
description: Crée une spec.md pour une nouvelle feature à partir d'une description courte. Usage : /specify <description>
argument-hint: <description-de-la-feature>
---

L'utilisateur veut spécifier une nouvelle feature : $ARGUMENTS

Étapes :

1. Lis `CLAUDE.md` et `specs/templates/spec.md`.
2. Liste les dossiers `specs/NN-*` existants pour déterminer le prochain numéro.
3. Délègue à l'agent `spec-writer` (utilise le Task tool avec `subagent_type: spec-writer`) en lui passant :
   - La description fournie par l'utilisateur.
   - Le numéro de spec à utiliser (NN+1).
   - Les fondations pertinentes à lire dans `specs/00-foundations/`.
4. Une fois l'agent terminé, affiche un résumé court (5 lignes max) et propose `/plan` comme prochaine étape.

Si la description est trop vague (moins de 10 mots ou pas claire), demande des précisions avant de déléguer.
