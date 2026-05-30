---
description: Implémente une tâche identifiée par son ID (ex : T-03-02). Usage : /implement T-NN-XX
argument-hint: <task-id>
---

Tâche cible : $ARGUMENTS

Étapes :

1. Si aucun ID n'est fourni, propose les tâches non complétées de la spec courante et demande laquelle.
2. Localise la tâche dans `specs/NN-*/tasks.md`.
3. Vérifie que les dépendances de la tâche sont complétées (cases cochées). Sinon, signale-le.
4. Lis :
   - `CLAUDE.md`
   - `specs/NN-*/spec.md` (contexte)
   - `specs/NN-*/plan.md` (architecture)
   - La tâche elle-même dans `tasks.md`
5. Délègue à `rust-coder` (Task tool, subagent_type rust-coder) en lui passant :
   - L'ID et le contenu complet de la tâche.
   - Le chemin du plan et de la spec.
6. Une fois `rust-coder` terminé, délègue à `test-engineer` (Task tool, subagent_type test-engineer) pour écrire ou compléter les tests de la tâche.
7. À la fin :
   - Coche la tâche dans `tasks.md`.
   - Lance `cargo check` puis `cargo test` et affiche le résultat.
   - Si bien vert : suggère `/review` avant commit ou la prochaine tâche.
   - Si rouge : signale les échecs et propose de relancer `rust-coder` sur le diff.

Note : si la tâche est marquée comme `[no-tests]` ou triviale (typage, doc), tu peux sauter l'étape 6.
