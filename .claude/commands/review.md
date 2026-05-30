---
description: Audit profond des changements en cours avant commit. Délègue à code-reviewer.
---

Étapes :

1. Vérifie qu'il y a bien des changements en cours via `git status`. Si rien à reviewer, signale-le et arrête.
2. Délègue à `code-reviewer` (Task tool, subagent_type code-reviewer).
3. Affiche le rapport produit par l'agent tel quel à l'utilisateur (Bloquants, Suggestions, OK, Build et tests, Verdict).
4. À la fin :
   - Si verdict "Mergeable", suggère `git add` puis `git commit` avec un message proposé basé sur la spec courante.
   - Si verdict "À corriger", propose de lancer `/implement <task>` ciblé ou d'éditer manuellement.
   - Si verdict "Refacto nécessaire", propose de revenir au plan via `/plan` ou de réviser la spec.

Ne modifie aucun fichier dans cette commande.
