# Plan : <titre de la feature>

**Spec** : `spec.md`
**Auteur** : rust-architect
**Date** : YYYY-MM-DD

## Architecture

Quels nouveaux modules ou modifications de modules existants. Donner un diagramme ASCII si utile.

```
src/
├── module_existant/    (modifié)
└── nouveau_module/
    ├── mod.rs
    └── ...
```

## Modèle de données

Structs Rust, enums, schéma SQL si applicable.

```rust
// pseudo-code
pub struct ExampleStruct {
    pub field: String,
}
```

```sql
-- migration nouvelle
CREATE TABLE ...
```

## API surface

Endpoints HTTP ou fonctions publiques exposées par le module.

| Méthode | Path | Description |
|---|---|---|
| GET | /audit/:id/... | ... |

## Dépendances nouvelles

| Crate | Version | Justification |
|---|---|---|
| nom_crate | 1.0 | Pourquoi celui-ci plutôt qu'un autre. |

## Flux principal

Diagramme texte du parcours utilisateur ou de la donnée.

```
Utilisateur -> POST /... -> handler -> service -> API publique
                                              -> DB
                                              -> retour HTML
```

## Erreurs

Variantes à ajouter ou réutiliser dans `AppError`.

## Stratégie de tests

- Unit : ...
- Integration : ...
- End to end (manuel ou cargo run) : ...

## Migration et compatibilité

Impact sur le code existant. Aucun si feature nouvelle pure.

## Estimation

- Taille : ~XX lignes de Rust + ~XX lignes de template HTML.
- Effort : ~X heures cumulées.
- Nombre de tâches estimées : ~N.

## Suite

Pour décomposer en tâches, lancer `/tasks` dans Claude Code.
