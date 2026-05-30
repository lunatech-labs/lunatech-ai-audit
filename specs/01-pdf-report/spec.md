# Spec : Rapport PDF V1

**ID** : 01-pdf-report
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

À la fin de l'audit solo, l'utilisateur voit ses résultats à l'écran (page web) puis peut télécharger un rapport PDF. Aujourd'hui le code Rust expose la route `/audit/:id/report.pdf` mais le contenu est un PDF stub vide d'une page. Cette spec décrit le rapport complet qu'on doit produire pour livrer une vraie valeur au client.

Le PDF est le livrable principal de l'audit. C'est ce que le client garde, partage en interne, présente à son COMEX. Sa qualité conditionne directement la perception de Lunatech comme partenaire AI sérieux. Il doit faire la passerelle entre un outil gratuit en self-service et une opportunité commerciale qualifiée.

## Problème

Trois manques aujourd'hui :

1. **Pas de livrable concret** : la page web HTML est éphémère, le client n'a rien à garder ou à partager.
2. **Crédibilité limitée** : sans support tangible et marqué Lunatech, l'audit reste perçu comme un quiz en ligne sans suite.
3. **Pas d'effet réseau** : un PDF de qualité circule en interne dans l'entreprise du client, ce que la page web ne permet pas.

## Solution proposée

Un PDF d'environ 8 à 12 pages, généré à la demande depuis `/audit/:id/report.pdf`, soigné typographiquement, marqué Lunatech, structuré en 7 sections : couverture, résumé exécutif, score et niveau de maturité, détail par dimension avec radar et benchmark, faisabilité du cas d'usage, plan d'action 30-60-90, méthodologie et sources.

Le PDF est généré en moins de 3 secondes, prêt à être imprimé ou partagé par email. Il ne contient aucune dépendance externe (polices embarquées, pas d'image distante).

## User stories

1. En tant que **commanditaire de l'audit**, je veux télécharger un PDF complet à la fin du parcours, pour pouvoir le partager avec mon COMEX et mes équipes.
2. En tant que **lecteur du PDF** (collègue qui n'a pas fait l'audit), je veux comprendre en moins de 2 minutes ce que dit le rapport en lisant uniquement le résumé exécutif.
3. En tant que **directeur métier**, je veux voir un plan d'action concret avec des étapes datées et des actions précises, pas des recommandations génériques.
4. En tant que **DSI**, je veux voir la méthodologie et les sources académiques pour valider la robustesse de l'évaluation.
5. En tant que **dirigeant**, je veux voir où mon entreprise se situe par rapport à la médiane sectorielle, pour calibrer mon ambition.
6. En tant qu'**équipe Lunatech**, je veux que le PDF soit clairement marqué et invite naturellement à un échange avec un consultant.

## Acceptance criteria

1. La route `/audit/:id/report.pdf` retourne un PDF valide en moins de 3 secondes pour un audit complété.
2. Le PDF fait entre 8 et 12 pages au format A4.
3. La page de couverture contient le logo Lunatech, le nom de l'entreprise auditée, son SIREN, la date de l'audit, et le titre "Audit AI-Readiness".
4. Le résumé exécutif (page 2) tient sur une page, contient le score global sur 100, le niveau de maturité AI-CAM (0 à 4), les 3 messages clés (1 force, 1 écart, 1 action prioritaire).
5. La section score (page 3) affiche le score sur 100, le niveau de maturité avec sa description, le gap perception vs signaux objectifs, et une jauge visuelle.
6. La section dimensions (pages 4 à 5) affiche un radar des 6 dimensions Cisco avec les scores du client, une comparaison à la médiane sectorielle (barres horizontales), et un court paragraphe par dimension expliquant ce qui contribue au score.
7. La section cas d'usage (page 6) reprend la description du use case saisie par le client, son score de faisabilité, et les 3 conditions à lever pour le rendre livrable.
8. La section plan d'action (pages 7 à 9) liste les actions sur 30, 60, et 90 jours, chaque action ayant un titre, une description en 2 à 3 phrases, un effort estimé, et un mapping vers une offre Lunatech ou un outil open source.
9. La section méthodologie (page finale) cite explicitement Cisco AI Readiness Index, NIST AI RMF, et au moins 3 papiers académiques avec auteur, année et titre.
10. Le PDF utilise une typographie cohérente (1 famille pour les titres, 1 pour le corps), des couleurs Lunatech (primaire et secondaire), pas d'em dash dans les textes.
11. Le PDF s'ouvre sans erreur dans Acrobat, Aperçu macOS, et Chrome.
12. Le PDF passe le test d'accessibilité minimum : titres hiérarchisés, métadonnées (titre, auteur, sujet) renseignées.
13. Un nom de fichier au format `audit-ai-<siren>-<YYYYMMDD>.pdf` est imposé via `Content-Disposition`.
14. Si l'audit n'est pas complété (étapes manquantes), la route retourne un PDF marqué "Audit partiel" avec uniquement les sections disponibles, ou un 404 selon la décision phase plan.

## Évolution V1.1 : alignement thème luxe

Cette section est un renvoi, pas une refonte de la V1 livrée. La V1 du rapport PDF utilise Inter et les couleurs de marque, avec une jauge. Depuis, une direction visuelle commune a été validée pour tout le produit : "Editorial sombre et or", documentée dans `specs/00-foundations/DESIGN_SYSTEM.md`, qui fait foi pour le web et le PDF.

Pour une V1.1 distincte, le thème Typst du rapport (`templates/report/theme.typ`) devra être accordé à ce design system :

- Palette encre profond et or, mêmes principes de respiration et de filets fins que sur le web.
- Titres en serif display à fort contraste, corps en Inter. Le PDF n'embarque aujourd'hui qu'Inter, accorder le thème impose d'embarquer une police serif display supplémentaire.
- Jauge de score et radar accordés à l'identité, cohérents avec le rendu web.

Décision à trancher en phase plan de cette V1.1 : embarquer ou non la police serif et avec quel poids, en restant sous la cible de 3 Mo par fichier. Cette V1.1 fera l'objet de son propre plan et de ses propres tâches. La présente spec et son `tasks.md` ne sont pas modifiés au delà de ce renvoi.

## Hors scope

- Personnalisation visuelle du PDF par le client (couleurs, logos client). On reste exclusivement Lunatech.
- Génération à la volée de graphiques personnalisés au-delà du radar et des barres comparatives (pas de timeline, pas de heatmap, ce sera V2).
- Versions multilingues (FR uniquement en V1, EN et NL en V2).
- Signature électronique ou watermarking.
- Compression ou optimisation taille en dessous de 1 Mo (cible est moins de 3 Mo, suffisant).
- Génération par email du PDF (V2 multi-respondent).
- Verbatims, citations d'invités (V2 multi-respondent).
- Comparaison à une cohorte autre que la médiane sectorielle V1 (V2 avec percentiles dynamiques).
- Templates exportables vers Word ou Google Docs.

## Risques et questions ouvertes

- **Contrainte technique imposée** : le moteur de génération PDF est **Typst** (décision projet, voir CLAUDE.md). Pas de printpdf, pas de wkhtmltopdf. Le plan détaille uniquement la structure du template Typst et son intégration Rust.
- **Risque taille fichier** : embarquer des polices custom et des SVG haute résolution peut faire gonfler le PDF. Mitigation : viser moins de 3 Mo, utiliser des polices open source légères (Inter, IBM Plex). Décision attendue : choisir les polices en phase plan.
- **Risque performance** : si la génération dépasse 3 secondes en production, on bascule en async + polling HTMX. Mitigation : profiler tôt avec un audit complet en local. Décision attendue : mesurer après les 3 premières tâches d'implémentation.
- **Risque accessibilité** : un PDF non taggué exclut les lecteurs assistés. Décision attendue : phase plan définit quel niveau on vise (PDF/UA strict ou tags basiques).
- **Question ouverte** : quel comportement si l'audit est partiel (l'utilisateur a quitté avant la fin) ? Recommandation : générer un PDF "Audit partiel" avec un bandeau visible, plutôt qu'un 404. À trancher au plan.
- **Question ouverte** : doit-on injecter une signature de consultant Lunatech assignable (par exemple "Auditeur recommandé : Nicolas Leroux") ? Recommandation : non en V1, l'audit est anonyme côté Lunatech. À discuter pour V1.1.

## Références

- `specs/00-foundations/DESIGN_SYSTEM.md` : identité visuelle "Editorial sombre et or" à accorder au PDF, voir la section Évolution V1.1.
- `specs/00-foundations/ARCHITECTURE.md` : route `/audit/:id/report.pdf` déjà déclarée.
- `specs/00-foundations/SCORING.md` : formule de scoring, niveaux AI-CAM, métrique gap perception, recommandations 30-60-90.
- `specs/00-foundations/BENCHMARK_DATA.md` : structure du benchmark sectoriel utilisé pour la comparaison.
- `specs/00-foundations/RESEARCH_BASE.md` : papiers académiques à citer dans la section méthodologie (Sadiq 2021, Bruton 2023, Schaefer 2024, Hradecky 2023, AlSheibani 2024).
- `src/report/pdf.rs` : stub existant à remplacer.
- Cisco AI Readiness Index 2025 : modèle de référence pour la section dimensions.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code une fois cette spec relue et validée.
