# Spec : Champs entreprise enrichis dans le rapport PDF

**ID** : 10-champs-entreprise-rapport
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

L'audit collecte automatiquement de nombreuses informations sur l'entreprise dès la création du dossier, à partir du SIREN, via les APIs publiques. Ces données sont persistées dans le champ `enrichment` du dossier d'audit. Le rapport PDF, lui, n'identifie aujourd'hui l'entreprise que par un minimum de champs sur sa couverture : raison sociale, SIREN, secteur, effectif et date de l'audit.

Une partie de la matière collectée reste donc inexploitée. L'année de création, l'adresse du siège, le site web détecté et d'autres signaux structurels dorment dans l'enrichment sans jamais apparaître dans le document remis au client.

Cette spec concerne l'équipe produit, l'ingénieur qui pilotera le rapport, le client qui lit son audit et le commercial Lunatech qui présente le document.

## Problème

Le bloc d'identification de l'entreprise dans le rapport est trop pauvre au regard de ce que Lunatech sait déjà de l'entreprise. Trois manques concrets :

1. **Identification incomplète.** Le client ne retrouve pas dans son rapport des faits simples et attendus comme l'âge de l'entreprise ou l'adresse de son siège, alors que ces données sont disponibles.
2. **Fiabilité perfectible des champs existants.** Le secteur et l'effectif s'appuient uniquement sur des colonnes persistées. Quand ces colonnes sont absentes, le champ disparaît du rapport alors qu'une valeur de repli existe parfois dans l'enrichment.
3. **Contexte de lecture absent.** L'âge de l'entreprise est un élément de contexte utile pour la lecture du score. La méthodologie reconnaît que l'âge influence la maturité organisationnelle. Le rapport ne le mentionne pas, ce qui prive le lecteur d'une clé de lecture.

Conséquence : le rapport paraît moins précis et moins crédible qu'il ne pourrait l'être, alors que la donnée est déjà là.

## Solution proposée

Le rapport présente un bloc d'identification de l'entreprise plus complet et plus fiable. Exprimé en termes utilisateur :

- Le bloc affiche la raison sociale, le SIREN, le secteur lisible, la taille ou l'effectif, l'année de création ou l'âge de l'entreprise, et l'adresse du siège quand elle est disponible.
- Quand c'est pertinent pour la lecture du score, le rapport peut ajouter un élément de contexte court et factuel, par exemple le fait que l'entreprise a été créée il y a un certain nombre d'années. L'âge est un signal de maturité organisationnelle reconnu par la méthodologie.
- Chaque champ est dérivé des données déjà collectées, avec un ordre de priorité clair : d'abord les colonnes persistées du dossier, puis un repli sur le champ `enrichment` quand la colonne est absente.
- La dégradation est gracieuse. Si une donnée manque partout, le champ est simplement omis. Jamais d'erreur de génération, jamais de placeholder disgracieux, jamais de valeur inventée.
- Le bloc respecte le thème luxe sombre et or du rapport, reste bilingue avec le français par défaut, sans em dash, sans emoji.

La spec ne prescrit pas l'implémentation. Le placement exact des champs, le format de l'âge, le choix entre couverture et bloc dédié, et la logique précise de repli reviennent à la phase plan. Le calcul reste côté Rust, le Typst ne fait que la mise en page, conformément à l'architecture du rapport.

### Données mobilisables

Les champs visés existent déjà dans les sources collectées :

- Raison sociale, SIREN, secteur et taille ou effectif sont déjà dérivés et affichés.
- L'année de création est disponible via l'INSEE. L'âge se calcule à partir de cette année.
- L'adresse du siège est disponible via la Recherche d'Entreprises.
- D'autres signaux structurels, comme un site web détecté, peuvent enrichir le bloc s'ils apportent une valeur de lecture et restent fiables.

### Distinction avec les specs voisines

- Cette spec porte sur les **faits entreprise** affichés dans le bloc d'identification ou la couverture du rapport, à savoir taille, secteur, âge et adresse. Elle est différente de `specs/06-rapport-provenance-donnees`, qui ajoute une section restituant **quelles sources** ont été interrogées et **ce qu'elles ont renvoyé**, dans une logique de transparence de la provenance. Il faut éviter le doublon : la présente spec affiche des faits sur l'entreprise, pas un inventaire des sources.
- Cette spec est aussi distincte d'une spec soeur prévue sur l'affichage de ce profil dans le **questionnaire** côté web. La logique de dérivation des champs entreprise pourrait être partagée entre le rapport et le questionnaire. C'est une opportunité de factorisation à signaler en phase plan, sans la prescrire ici.

## User stories

1. En tant que **client qui lit son rapport**, je veux **retrouver mon entreprise décrite avec précision, son secteur, sa taille, son âge et son siège**, pour **reconnaître immédiatement que l'audit porte bien sur ma structure et lui faire confiance**.
2. En tant que **client**, je veux **que l'âge de mon entreprise soit mis en contexte avec le score**, pour **comprendre comment ma maturité organisationnelle est prise en compte**.
3. En tant que **commercial Lunatech**, je veux **présenter un document crédible et précis dès la première page**, pour **renforcer la confiance du client dans la qualité de l'audit**.
4. En tant que **client dont une donnée publique est incomplète**, je veux **que le rapport reste propre et sans champ vide ni valeur erronée**, pour **garder un document professionnel même en données partielles**.

## Acceptance criteria

1. Pour un audit dont l'enrichissement a réussi, le rapport affiche un bloc d'identification de l'entreprise contenant au minimum la raison sociale, le SIREN, le secteur lisible, la taille ou l'effectif, l'année de création ou l'âge, et l'adresse du siège.
2. L'âge ou l'année de création provient des données collectées et apparaît sous une forme lisible, par exemple l'âge en années ou une mention du type entreprise créée il y a un certain nombre d'années.
3. Quand une colonne persistée est absente mais que la donnée existe dans le champ `enrichment`, le rapport utilise la valeur de repli plutôt que d'omettre le champ.
4. Quand une donnée manque dans les colonnes et dans l'enrichment, le champ correspondant est proprement omis du rapport, sans placeholder, sans valeur inventée et sans erreur de génération.
5. Aucune donnée non vérifiée issue du scraping n'est présentée comme un fait certain sur l'entreprise.
6. La pagination du PDF reste dans la fourchette de huit à douze pages.
7. Aucun texte du bloc ne contient d'em dash ni d'emoji.
8. Le bloc respecte le thème luxe sombre et or du rapport et reste cohérent en français et en anglais.
9. L'audit de démonstration continue de générer un rapport valide, sans régression sur les sections existantes ni sur la page de résultats.

## Hors scope

- L'affichage du profil entreprise dans le questionnaire côté web. Couvert par la spec soeur dédiée au profil dans le questionnaire.
- La section de restitution de la provenance des données. Couverte par `specs/06-rapport-provenance-donnees`.
- Toute modification du scoring, des formules, des poids ou des seuils. Cette spec est purement descriptive et n'influence pas le score.
- Tout nouvel appel réseau ou toute nouvelle source de données. La spec lit uniquement ce qui est déjà collecté et persisté.
- L'ajout ou la correction d'une source d'enrichissement.

## Risques et questions ouvertes

- **Risque** : incohérence possible entre une colonne persistée et la valeur correspondante dans le champ `enrichment`. | Mitigation : la phase plan fixe l'ordre de priorité, en principe la colonne persistée prime et l'enrichment sert de repli.
- **Risque** : la place disponible sur la couverture peut être insuffisante pour tous les nouveaux champs. | Mitigation : la phase plan tranche entre enrichir la couverture et créer un bloc dédié, en validant la pagination en non régression.
- **Risque** : les données issues du scraping peuvent être peu fiables. | Mitigation : ne pas afficher un champ non vérifié comme un fait, conformément au critère cinq.
- **Question** : sous quelle forme afficher l'âge, année de création ou nombre d'années écoulées ? | Décision attendue : phase plan.
- **Question** : faut-il afficher l'adresse complète du siège ou une forme abrégée ? | Décision attendue : phase plan.
- **Question** : la logique de dérivation des champs entreprise doit-elle être factorisée avec la spec soeur du questionnaire ? | Décision attendue : phase plan.

## Références

- `src/report/data.rs` : `ReportMeta` et `ReportData::build`. Le champ `enrichment` du dossier n'y est aujourd'hui pas lu, c'est le point d'entrée naturel de l'enrichissement du bloc.
- `templates/report/sections/cover.typ` : couverture affichant aujourd'hui SIREN, secteur, effectif et date.
- `src/routes/enrich.rs` : composition du blob `enrichment` persisté, sources et clés JSON disponibles.
- `src/enrichment/insee_sirene.rs` : année de création et autres signaux structurels INSEE.
- `src/enrichment/recherche_entreprises.rs` : adresse du siège et identification de l'entreprise.
- `specs/00-foundations/PUBLIC_DATA_SOURCES.md` : sources, signaux dérivés, dont l'âge entreprise comme influence sur la maturité organisationnelle.
- `specs/00-foundations/SCORING.md` : méthodologie de score et maturité.
- `specs/00-foundations/DESIGN_SYSTEM.md` : thème luxe sombre et or à respecter.
- `specs/06-rapport-provenance-donnees/spec.md` : spec voisine sur la provenance, à ne pas dupliquer.
- Spec soeur prévue sur le profil entreprise dans le questionnaire, opportunité de factorisation.
- `CLAUDE.md` : dégradation gracieuse, bilingue, pas d'em dash, pas d'emoji, pagination du rapport.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code une fois cette spec relue et validée.
