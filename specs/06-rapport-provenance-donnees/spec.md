# Spec : Section provenance des données dans le rapport PDF

**ID** : 06-rapport-provenance-donnees
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

L'audit s'appuie sur une triangulation entre signaux externes, déclaratif et faisabilité du cas d'usage. Les signaux externes proviennent d'APIs publiques interrogées automatiquement à partir du SIREN : INSEE Sirene, Recherche d'Entreprises, BODACC, GitHub, le site web de l'entreprise, et à terme France Travail. C'est l'un des différenciateurs annoncés face aux concurrents, qui se contentent du pur déclaratif.

Aujourd'hui le rapport PDF ne dit rien de ces sources. Le champ `enrichment` est bien collecté et persisté en base lors de la création de l'audit, mais `ReportData::build` ne le lit jamais. Le client reçoit un score et un plan d'action sans aucune visibilité sur ce que Lunatech a réellement consulté ni sur ce que chaque source a apporté. La section méthodologie existante ne cite que les références académiques du référentiel, pas les sources de données opérationnelles propres à l'entreprise auditée.

Cette spec concerne l'équipe produit, l'ingénieur qui pilotera le rapport et la promesse commerciale faite au client.

## Problème

La valeur perçue de l'audit repose en partie sur la crédibilité de l'enrichissement automatique. Sans restitution, le client ne peut ni vérifier ni faire confiance au travail effectué en arrière-plan. Trois manques concrets :

1. **Aucune transparence sur la provenance.** Le rapport affirme des signaux externes sans dire d'où ils viennent. Le client ne sait pas que son site web, son organisation GitHub ou ses annonces BODACC ont été analysés.
2. **Aucune restitution de ce qui a été trouvé.** Même quand une source renvoie un signal exploitable, par exemple une organisation GitHub avec des dépôts orientés data, ce constat n'est jamais montré au client.
3. **Risque d'affirmation trompeuse.** La page d'accueil et le discours commercial annoncent un ensemble de sources. Or certaines peuvent ne rien renvoyer pour une entreprise donnée, par dégradation gracieuse ou parce que la source n'est pas encore branchée, comme France Travail aujourd'hui. Restituer la provenance sans distinguer ce qui a réellement contribué reviendrait à mentir par omission.

## Solution proposée

Le rapport PDF gagne une section dédiée à la provenance des données, qui restitue au client, source par source, ce qui a été interrogé et ce qui en a été tiré. Exprimé en termes utilisateur :

- Pour chaque source consultée, le rapport indique son nom lisible, ce qu'elle apporte à l'audit, et l'état du résultat : un signal exploitable a été trouvé, la source a été interrogée mais n'a rien renvoyé d'exploitable, ou la source n'a pas pu être interrogée.
- Quand un signal exploitable existe, le rapport en donne un résumé court et factuel, sans jargon. Par exemple le secteur et la tranche d'effectif issus de l'INSEE, la présence d'une organisation GitHub publique et le nombre de dépôts, des annonces légales récentes au BODACC, des indices de stack technique trouvés sur le site web.
- Une source qui n'a rien apporté est affichée honnêtement comme telle, sans être masquée et sans être présentée comme contributive. Une source non branchée est signalée comme non interrogée, jamais comme interrogée sans résultat.
- La section reste lisible et tient dans la tonalité éditoriale du rapport : français par défaut, anglais supporté, sans em dash, sans emoji, accordée au thème luxe sombre et or existant.

La spec ne prescrit pas l'implémentation. Le choix de la structure de données intermédiaire, la dérivation des résumés par source et le placement de la section dans le document reviennent à la phase plan. Le calcul reste côté Rust, le Typst ne fait que la mise en page, conformément à l'architecture du rapport.

## User stories

1. En tant que **client qui reçoit son rapport**, je veux **voir quelles sources publiques ont été consultées sur mon entreprise**, pour **comprendre sur quoi repose l'évaluation et lui faire confiance**.
2. En tant que **client**, je veux **un résumé clair de ce que chaque source a apporté**, pour **vérifier que les constats correspondent à la réalité de mon entreprise**.
3. En tant que **commercial Lunatech**, je veux **que le rapport matérialise la triangulation annoncée**, pour **démontrer le différenciateur face aux concurrents purement déclaratifs**.
4. En tant que **responsable conformité**, je veux **que le rapport ne prétende jamais avoir interrogé une source qui ne l'a pas été**, pour **éviter toute affirmation trompeuse vis à vis du client**.

## Acceptance criteria

1. Le rapport PDF contient une section dédiée à la provenance des données, distincte de la section méthodologie qui cite les références académiques.
2. Pour un audit dont l'enrichissement a réussi sur plusieurs sources, la section liste chaque source consultée avec un nom lisible, sa contribution à l'audit et l'état du résultat.
3. Quand une source a renvoyé un signal exploitable, un résumé court et factuel de ce signal apparaît dans le rapport, dérivé des données réellement collectées dans le champ `enrichment`, et non d'un texte générique.
4. Quand une source a été interrogée mais n'a rien renvoyé d'exploitable, elle apparaît avec un état explicite de ce type, sans être présentée comme contributive.
5. Quand une source n'a pas pu être interrogée, par exemple France Travail tant que son intégration n'est pas branchée, elle apparaît comme non interrogée et n'est jamais affichée comme interrogée sans résultat. Vérifiable sur un audit dont France Travail n'a pas tourné.
6. Pour un audit partiel ou dont tout l'enrichissement a échoué, la section se dégrade proprement, sans page vide ni erreur de génération, conformément à la dégradation gracieuse de `CLAUDE.md`. Le PDF reste valide et dans la fourchette de pagination existante.
7. Aucun texte de la section ne contient d'em dash ni d'emoji, conformément aux règles d'entreprise.
8. La section respecte le thème luxe sombre et or du rapport et reste cohérente en français et en anglais.
9. Aucune régression sur les sections existantes du rapport, sur la page de résultats et sur l'audit de démonstration issu du seed.

## Hors scope

- Modification des formules, poids ou seuils de scoring. La section est purement restitutive et n'influence pas le score.
- Implémentation ou correction d'une source d'enrichissement, en particulier le branchement de France Travail, couvert par `specs/07-france-travail-enrichment/spec.md`. Cette spec se contente de restituer ce que l'enrichissement fournit, y compris l'absence de France Travail.
- Ajout de nouvelles sources publiques non déjà collectées.
- Refonte de la section méthodologie existante.
- Restitution de la provenance dans la page de résultats HTML. La spec vise le PDF. Une extension à la page HTML pourra faire l'objet d'une spec ultérieure.

## Risques et questions ouvertes

- **Risque** : restituer des données brutes pourrait exposer des informations sensibles ou peu fiables issues du scraping. | Mitigation : la phase plan définit un résumé factuel et borné par source, sans recopier de contenu brut non vérifié.
- **Risque** : ajouter une section pourrait faire sortir le PDF de sa fourchette de pagination. | Mitigation : valider la pagination en non régression, prévoir une mise en page compacte.
- **Question** : la section liste-t-elle uniquement les sources ayant contribué, ou bien toutes les sources prévues avec leur état, y compris celles sans résultat ? | Décision attendue : phase plan. La spec exige au minimum que les sources non interrogées soient distinguées des sources interrogées sans résultat.
- **Question** : faut-il dater la collecte des signaux dans le rapport ? | Décision attendue : phase plan.
- **Question** : où placer la section dans le document, avant ou après la méthodologie ? | Décision attendue : phase plan.

## Références

- `src/report/data.rs` : `ReportData` et sa construction. Le champ `enrichment` n'y est aujourd'hui pas lu, c'est le point d'entrée naturel du correctif.
- `src/routes/enrich.rs` : composition du blob `enrichment` persisté, sources et clés JSON disponibles.
- `src/enrichment/` : modules par source, types de signaux retournés.
- `templates/report/sections/methodology.typ` : section existante à ne pas confondre avec la nouvelle section provenance.
- `templates/report/report.typ`, `theme.typ`, `components.typ` : mise en page et thème luxe sombre et or à respecter.
- `specs/00-foundations/PUBLIC_DATA_SOURCES.md` : liste des sources, signaux dérivés et pondérations.
- `CLAUDE.md` : dégradation gracieuse, bilingue, pas d'em dash, pas d'emoji.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code une fois cette spec relue et validée.
