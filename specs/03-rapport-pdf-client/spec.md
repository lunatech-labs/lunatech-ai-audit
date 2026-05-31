# Spec : Rapport PDF client marqué Lunatech

**ID** : 03-rapport-pdf-client
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

Lunatech AI Audit produit un score de maturité AI sur 100, décliné en 6 dimensions Cisco, à partir d'un SIREN, d'un enrichissement automatique et d'un court questionnaire. Une fois l'audit terminé, le dirigeant ou son équipe a besoin d'un livrable autonome, partageable en interne, sans avoir à revenir sur la page de résultats.

Ce livrable sert deux publics. D'un côté, le client final qui veut un document propre à diffuser à son COMEX ou à son conseil. De l'autre, le commercial Lunatech qui veut un support qualifiant pour ouvrir la conversation après l'audit. Il faut donc un PDF marqué Lunatech, prêt à envoyer en l'état, sans retouche manuelle.

## Problème

Aujourd'hui les outils concurrents proposent un score abstrait à l'écran, parfois un email récapitulatif, rarement un document professionnel partageable. Le client ne peut pas s'approprier le résultat ni le diffuser. La friction est triple.

- Le dirigeant ne peut pas embarquer ses pairs sans copier coller des chiffres dans un slide.
- Le score affiché à l'écran s'oublie en quelques jours et perd sa valeur d'ancrage.
- Lunatech n'a pas de support tangible pour rappeler son rôle de tiers de confiance et amorcer une suite commerciale.

Le manque concret : un document unique, daté, marqué, qui rassemble score, comparaison sectorielle, forces, écarts et plan d'action en quelques pages.

## Solution proposée

À la fin du parcours d'audit, le client peut télécharger un rapport PDF complet directement depuis la page de résultats. En parallèle, un email est envoyé à l'adresse renseignée pendant l'audit, contenant un lien sécurisé vers le même rapport. Le client peut ainsi retrouver son document plusieurs jours après, sans avoir à conserver l'onglet ouvert.

Le rapport est généré à la volée à partir des données déjà calculées (score, dimensions, benchmark, recommandations). Il est marqué Lunatech (logo, couleurs, mentions légales) et structuré pour être lu en moins de 10 minutes par un dirigeant non technique. Pas de version white label en V1 : tous les rapports portent l'identité visuelle Lunatech.

Le rapport est disponible en français et en anglais, dans la langue choisie par l'utilisateur au moment du téléchargement. La langue par défaut est le français. Les deux versions ont strictement le même contenu structurel (mêmes sections, mêmes graphiques, mêmes sources), seuls les libellés et textes changent. L'email envoyé au client suit la même langue que le rapport.

Le rapport ne contient aucun placeholder ni aucune mention "brouillon". Il est livré dans un état définitif, daté du jour, prêt à être transféré par email à un comité ou à un partenaire. Le contenu est rédigé sans em dash et sans emoji, quelle que soit la langue.

Le rapport reprend exactement les éléments déjà visibles à l'écran sur la page de résultats, mais dans une mise en page conçue pour l'impression et la diffusion. Il cite les sources méthodologiques (Cisco AI Readiness Index, Bruton 2023, NIST AI RMF, Schaefer 2024, Sopra Steria 2025) pour asseoir la crédibilité.

## User stories

1. En tant que **dirigeant d'une PME**, je veux **télécharger un rapport PDF récapitulatif à la fin de l'audit**, pour **le partager à mon comité de direction sans avoir à reproduire les chiffres manuellement**.
2. En tant que **DSI**, je veux **voir un radar des 6 dimensions et la comparaison à mon secteur**, pour **identifier rapidement où je suis en retard par rapport à mes pairs**.
3. En tant que **responsable transformation**, je veux **un plan d'action 30-60-90 jours concret**, pour **savoir quoi mettre en chantier dès la semaine prochaine**.
4. En tant que **commercial Lunatech**, je veux **envoyer un PDF marqué Lunatech au prospect après l'audit**, pour **ouvrir une conversation qualifiée et positionner notre expertise**.
5. En tant que **lecteur exigeant du rapport**, je veux **voir les sources méthodologiques citées**, pour **avoir confiance dans la rigueur du diagnostic**.
6. En tant que **client final**, je veux **un document propre, daté, sans mention provisoire**, pour **pouvoir le diffuser tel quel à mes pairs**.
7. En tant que **client final**, je veux **recevoir par email un lien vers mon rapport**, pour **pouvoir le retrouver plus tard sans avoir à refaire l'audit ou à conserver l'onglet ouvert**.

## Acceptance criteria

1. Depuis la page de résultats d'un audit terminé, un lien ou bouton permet de télécharger un fichier PDF en un seul clic.
2. Le PDF est servi avec le type MIME `application/pdf` et un nom de fichier explicite incluant la raison sociale et la date de l'audit.
3. La première page du PDF affiche le logo Lunatech, la raison sociale du client, le SIREN, le secteur NAF, la tranche d'effectif et la date d'audit.
4. Le PDF contient un radar des 6 dimensions Cisco étiquetées en français : Stratégie, Données, Infrastructure, Talents, Gouvernance, Culture.
5. Le score global sur 100 est affiché de manière visible, accompagné du niveau de maturité AI-CAM correspondant (Ad-hoc, Initial, Reproductible, Défini, Optimisé).
6. Le PDF contient une section de comparaison sectorielle qui indique le percentile du client dans son secteur et sa tranche d'effectif, avec la taille de l'échantillon de référence.
7. Le PDF liste exactement 3 forces, classées de la plus marquée à la moins marquée, avec un libellé en français et une phrase d'explication.
8. Le PDF liste exactement 3 écarts à combler, classés du plus critique au moins critique, avec un libellé en français et une phrase d'explication.
9. Le PDF contient un plan d'action structuré en 3 horizons : 30 jours, 60 jours, 90 jours. Chaque horizon liste 2 à 4 actions concrètes avec un effort estimé (faible, moyen, élevé).
10. Une section "Méthodologie et sources" cite Cisco AI Readiness Index, Bruton et al. 2023 (AI-CAM), NIST AI RMF, Schaefer et al. 2024 et Sopra Steria 2025, avec leurs URLs.
11. Le pied de page de chaque page contient la mention Lunatech, le numéro de page courante et le nombre total de pages.
12. Le PDF ne contient aucun em dash, aucun emoji, aucun placeholder textuel (pas de "TODO", pas de "lorem ipsum", pas de "draft", pas de "à compléter").
13. Tout le contenu du PDF (titres, paragraphes, étiquettes de graphiques, légendes, libellés du radar, pied de page, mentions légales) est rendu dans la langue choisie par l'utilisateur, français ou anglais. Aucun mélange des deux langues dans un même rapport.
14. Le PDF s'ouvre correctement dans les lecteurs courants (Aperçu macOS, Adobe Reader, Chrome PDF viewer) sans avertissement ni police manquante.
15. Pour un même audit, deux téléchargements successifs produisent un PDF au contenu identique (idempotence sur les données scorées).
16. Le PDF est généré et téléchargé en moins de 5 secondes après le clic sur le bouton.
17. Si l'audit n'est pas terminé, la tentative de téléchargement est refusée avec un message clair en français indiquant qu'il faut d'abord compléter le questionnaire.
18. À la fin de l'audit, un email est envoyé automatiquement à l'adresse renseignée par le client. L'email est marqué Lunatech (expéditeur, objet, signature) et contient un lien direct vers le téléchargement du rapport.
19. Le lien envoyé par email est utilisable pendant au moins 30 jours après la fin de l'audit. Au delà, une page d'information en français invite le client à relancer un audit.
20. Le lien d'accès au PDF par email n'est pas devinable (token aléatoire d'au moins 128 bits intégré à l'URL). Il ne révèle ni le SIREN ni l'identifiant interne d'audit.
21. Si l'envoi de l'email échoue, le téléchargement direct depuis la page de résultats reste possible, et l'erreur est tracée côté serveur sans interrompre le parcours utilisateur (graceful degradation).
22. Le PDF contient une section "Gap de perception" qui affiche l'écart entre le score déclaré (questionnaire) et le score reconstruit à partir des signaux externes. La valeur est positive, négative ou proche de zéro.
23. La section "Gap de perception" inclut un paragraphe d'explication en français accessible à un dirigeant non technique. Le texte précise ce que mesure l'indicateur, comment il est calculé, et comment l'interpréter selon trois zones : surévaluation (> +15), cohérence (entre -15 et +15), sous-évaluation (< -15).
24. La section "Gap de perception" cite au moins deux des sources qui motivent la mesure (Sopra Steria 2025, METR RCT 2025, arXiv 2502.15870), avec une formulation neutre et non culpabilisante en cas de surévaluation.
25. Le PDF affiche en couverture et en pied de page un numéro de référence unique au format `LUNA-YYYYMMDD-XXXXXX`, où `YYYYMMDD` est la date de finalisation de l'audit et `XXXXXX` une suite de 6 caractères alphanumériques majuscules dérivée de manière déterministe de l'identifiant d'audit. Deux audits différents produisent deux numéros différents.
26. Le numéro de référence est imprimé dans le sujet ou le corps de l'email envoyé au client, pour faciliter le support et le rappel commercial.
27. Le PDF n'affiche jamais l'adresse email du client, ni en couverture, ni dans les métadonnées du document. L'email reste interne à l'application et à l'envoi du lien.
28. Le PDF contient une demi-page "Prochaines étapes avec Lunatech" (ou "Next steps with Lunatech" en anglais), placée juste avant la section "Méthodologie et sources", avec : une phrase d'accroche neutre reliant le diagnostic à l'offre Lunatech, trois modalités d'accompagnement décrites en une ligne chacune (atelier de cadrage offert, prototypage rapide 4 à 6 semaines, accompagnement long sur une dimension faible), une mention de contact unique (adresse email Lunatech générique + invitation à indiquer le numéro de référence du rapport), une mention que l'audit est offert et sans engagement. Aucun superlatif commercial.
29. Au moment du téléchargement, l'utilisateur peut explicitement choisir la langue du rapport (FR ou EN) via un sélecteur visible sur la page de résultats. Le choix est conservé en session côté serveur et appliqué également à l'email envoyé.
30. À l'arrivée sur la page de résultats, la langue initiale est déterminée selon l'ordre suivant : choix utilisateur déjà stocké en session > entête HTTP `Accept-Language` du navigateur > français par défaut.
31. Les deux versions FR et EN d'un même audit contiennent strictement les mêmes données (score global, valeurs du radar, percentile, gap de perception, plan 30-60-90), seules les langues des libellés diffèrent. Aucune version n'omet, ajoute ou modifie une section.
32. Le nom de fichier du PDF reflète la langue du rapport : `rapport-LUNA-YYYYMMDD-XXXXXX.pdf` en français, `report-LUNA-YYYYMMDD-XXXXXX.pdf` en anglais.
33. Le lien d'accès par email mène à un PDF rendu dans la langue dans laquelle l'email a été envoyé. Si l'utilisateur change ensuite de langue dans l'application, les téléchargements suivants reflètent la nouvelle langue, mais l'URL tokenisée déjà envoyée par email continue de servir la langue d'origine.

## Hors scope

- Version interactive ou web du rapport (la page de résultats reste séparée).
- Affichage de l'adresse email du client dans le PDF.
- Personnalisation par le client de la mise en page, des couleurs ou des sections affichées.
- Autres langues que français et anglais (néerlandais, allemand, espagnol). Reportées à V2.
- Signature électronique du PDF ou watermark cryptographique.
- Export dans d'autres formats (Word, PowerPoint, Markdown).
- Édition manuelle ou correction du contenu avant téléchargement.
- Stockage long terme et archivage des PDFs générés. La V1 régénère à la demande à partir des données en base.
- Personnalisation du contenu selon le profil du destinataire (DSI vs COMEX vs direction métier).
- Comparaison à des entreprises nommées ou à un panel de pairs identifiés. La comparaison reste agrégée par secteur et tranche d'effectif.
- Personnalisation dynamique du contenu de la page "Prochaines étapes avec Lunatech" en fonction du score ou du niveau AI-CAM. V1 fournit une version unique, sobre. Reporté à V2 sous condition d'avoir des données d'usage.

## Risques et questions ouvertes

- **Risque** : le rendu graphique du radar et des barres de comparaison sectorielle peut varier selon les polices disponibles. Mitigation : embarquer les polices dans le moteur de rendu et tester sur 3 lecteurs PDF de référence avant validation.
- **Risque** : le plan 30-60-90 peut paraître générique si toutes les entreprises d'un même secteur reçoivent des recommandations similaires. Mitigation : varier les libellés selon la dimension la plus faible et selon le cas d'usage prioritaire déclaré.
- **Risque** : un score très bas (niveau 0 Ad-hoc) peut produire un rapport démoralisant pour le client. Mitigation : prévoir une tonalité bienveillante et orientée action, validée éditorialement.
- **Risque** : la mention Lunatech sur un rapport partagé externement peut être perçue comme intrusive si le client veut le présenter en interne sans marque tierce. Mitigation : positionner la marque en pied de page et en couverture seulement, pas dans chaque section.
- **Décision actée 2026-05-30** : pas de white label en V1, tous les rapports portent l'identité visuelle Lunatech (logo en couverture et pied de page).
- **Décision actée 2026-05-30** : un email est envoyé automatiquement avec un lien vers le rapport, en complément du téléchargement direct.
- **Décision actée 2026-05-30** : le gap de perception est inclus dans le PDF, avec un paragraphe pédagogique expliquant la mesure, son calcul et son interprétation. Ton bienveillant et non culpabilisant.
- **Décision actée 2026-05-30** : l'email du client n'apparaît jamais dans le PDF (ni couverture, ni métadonnées). Il reste interne à l'application.
- **Décision actée 2026-05-30** : un numéro de référence `LUNA-YYYYMMDD-XXXXXX` est imprimé en couverture et pied de page du rapport, et repris dans l'email. Format déterministe à partir de la date de fin d'audit et de l'identifiant d'audit. Date en UTC.
- **Décision actée 2026-05-30** : le PDF inclut une demi-page "Prochaines étapes avec Lunatech" sobre (3 modalités d'accompagnement + 1 contact email). Pas de personnalisation par score en V1.
- **Décision actée 2026-05-30** : le rapport et l'email sont disponibles en français et en anglais (FR par défaut). L'utilisateur choisit explicitement via un sélecteur de langue sur la page de résultats. Décision impacte aussi `CLAUDE.md` (règle "tout en français" remplacée par "bilingue FR + EN"). Néerlandais, allemand et espagnol reportés en V2.
- **Décision actée 2026-05-30** : brouillon de traduction EN (PDF, emails, libellés des recommandations 30-60-90, libellés des forces et écarts) rédigé par l'agent au moment de l'implémentation, relecture marketing après merge, identique à la version FR.
- **Décision actée 2026-05-31** : l'anglais a été entièrement implémenté et validé (prose traduite dans le catalogue i18n, canary de parité FR/EN dans les deux sens), puis **désactivé de l'affichage pour le moment** sur décision PO, en attendant la relecture marketing de la copie EN. Concrètement : rendu re-épinglé FR (`render_locale` renvoie `Locale::Fr`), sélecteur de langue retiré de la page de résultats, PDF et email servis en FR. Tout le mécanisme et les traductions restent en place et sont réactivables sans réécriture (débrider `render_locale` + réafficher le sélecteur). Les AC #13/#31 sont satisfaits au niveau du code ; leur exposition utilisateur est différée.
- **Décision actée 2026-05-31** : les recommandations du plan 30-60-90 sont désormais pilotées par les réponses réelles au questionnaire. Les 6 actions de dimension se déclenchent sur le score DECLARE (`from_answers`) au seuil < 50, et non plus sur le score mixé. L'action à 90 jours n'est plus un POC inconditionnel : elle est conditionnée au stade d'adoption q3_stage, avec un POC pour un stade précoce (<= 2) et une reco "Passer à l'échelle vos cas d'usage AI" pour une entreprise mature (>= 3). Les questions Q6 (Infrastructure) et Q8 (Gouvernance) ont été ajoutées au questionnaire pour alimenter ces dimensions. Conséquence : le plan reflète la situation réelle et peut être plus court pour une entreprise mature, ce qui assouplit l'AC "2 à 4 actions par horizon" au profit de la pertinence. Voir `specs/00-foundations/SCORING.md`.
- **Question** : quel fournisseur d'envoi d'email pour la V1 (SMTP Lunatech, Postmark, Resend, SES) ? Décision attendue : ops, avant le plan détaillé d'envoi.
- **Question** : quelles langues seront supportées en V2 (anglais d'abord, ou néerlandais en priorité compte tenu de la zone Lunatech) ? Décision attendue : produit, en lien avec la roadmap commerciale.
- **Question** : le PDF doit-il inclure une page "Prochaines étapes avec Lunatech" avec un appel à l'action commercial explicite, ou rester neutre ? Décision attendue : produit et marketing.

## Références

- `specs/00-foundations/ARCHITECTURE.md` : route `GET /audit/:id/report.pdf`, position de la génération PDF dans le flux utilisateur.
- `specs/00-foundations/SCORING.md` : formule du score global, niveaux AI-CAM, calcul des recommandations 30-60-90, gap de perception.
- `specs/00-foundations/BENCHMARK_DATA.md` : structure des percentiles p25, p50, p75 par section NAF et tranche d'effectif.
- `specs/00-foundations/RESEARCH_BASE.md` : sources à citer dans la section méthodologie du rapport.
- `specs/00-foundations/QUESTIONNAIRE.md` : questions dont les réponses alimentent les libellés des forces et des écarts.
- Cisco AI Readiness Index 2025, 6 piliers.
- Bruton et al. 2023, AI-CAM, 5 niveaux de maturité.
- NIST AI RMF, fonctions Govern, Map, Measure, Manage.

## Suite

Pour passer à la phase suivante, lancer `/plan` dans Claude Code.
