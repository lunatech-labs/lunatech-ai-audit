---
description: Décompose le plan en tâches atomiques numérotées (tasks.md).
argument-hint: [numéro-de-spec optionnel]
---

Argument optionnel : $ARGUMENTS

Étapes :

1. Identifie la spec cible (numéro fourni ou la plus récente avec un `plan.md` mais sans `tasks.md`).
2. Lis `spec.md`, `plan.md`, `CLAUDE.md` et `specs/templates/tasks.md`.
3. Crée `specs/NN-<slug>/tasks.md` directement (pas besoin d'agent).
4. Chaque tâche doit :
   - Avoir un identifiant `T-NN-01`, `T-NN-02`, etc.
   - Être atomique : réalisable en moins de 60 minutes par un Rust engineer.
   - Avoir un critère d'acceptation observable (test qui passe, endpoint qui répond, etc.).
   - Lister les fichiers à toucher.
   - Indiquer si elle dépend d'autres tâches.
5. Ordonne les tâches dans un ordre exécutable (dépendances en premier).
6. Termine en proposant `/implement T-NN-01` pour démarrer.

Format de chaque tâche :

```markdown
### T-NN-XX <titre court>

**Description** : ...
**Fichiers** : `src/...`
**Dépend de** : T-NN-YY (ou "aucune")
**Critère d'acceptation** : ...
**Effort estimé** : ~30 min
```
