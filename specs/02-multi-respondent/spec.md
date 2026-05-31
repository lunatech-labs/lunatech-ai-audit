# Spec : Audit étendu multi-répondants

**ID** : 02-multi-respondent
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

Le mode solo (V1) demande à une seule personne, souvent un dirigeant ou un DSI, d'auto-évaluer la maturité AI de l'entreprise. Ce mode est conçu pour la conversion : 5 minutes, sans friction, sans inscription. Il est suffisant pour donner une première photo et générer un lead commercial.

La littérature montre cependant que l'auto-évaluation par un seul répondant introduit un biais systématique :

- Sopra Steria 2025 mesure un gap de 21 points entre dirigeants UK (65% positifs sur la maturité AI) et managers intermédiaires (44%).
- METR RCT 2025 documente un gap perception vs réalité de 40 points sur la productivité AI.
- Hradecky et al. 2023 (perspective sociotechnique) et arXiv 2502.15870 recommandent explicitement le multi-répondant pour ce type de diagnostic.

Cette feature ajoute un mode "audit étendu" proposé après livraison du rapport solo. Le commanditaire invite 3 à 8 collègues via lien anonyme. Chacun répond en 3 minutes maximum. Un rapport étendu est produit, intégrant un score de consensus et une carte des écarts de perception inter-profils.

## Problème

Trois manques aujourd'hui :

1. **Biais d'auto-évaluation** : le score du mode solo dépend du profil unique qui répond. Un dirigeant optimiste sortira un score plus haut qu'un manager terrain dans la même entreprise.
2. **Friction zéro action** : le mode solo livre un rapport mais ne crée pas d'occasion d'engagement plus profond. Les leads commerciaux qualifiés (clients sérieux) n'ont pas de chemin pour aller plus loin sans signer un devis.
3. **Crédibilité commerciale** : un livrable basé sur une voix unique est moins défendable qu'un diagnostic croisé sur 5 voix.

## Solution proposée

À la fin du parcours solo, après affichage du score et du téléchargement du PDF, l'utilisateur voit une proposition : **"Approfondissez votre audit. Invitez 3 à 8 collègues à répondre anonymement. Vous recevrez un rapport étendu sous 7 jours avec score de consensus, carte des écarts de perception et zones de friction."**

S'il accepte :

1. Il saisit son email pour recevoir le rapport étendu.
2. Il invite par email 3 à 8 collègues en précisant pour chacun le rôle attendu (décideur, manager, technique, opérationnel métier).
3. Chaque invité reçoit un email avec un lien unique anonyme. Il répond au questionnaire en 3 minutes (version raccourcie du questionnaire solo, focus sur les dimensions humaines).
4. Quand au moins 3 invités ont répondu OU 7 jours se sont écoulés, le rapport étendu est généré et envoyé par email au commanditaire.

Le rapport étendu reprend la structure du PDF solo, en ajoutant :

- **Score de consensus** : écart-type des scores par dimension entre répondants.
- **Carte de chaleur** : 6 dimensions × profils (décideur, manager, technique, métier).
- **Top 3 zones de friction** : dimensions où le gap COMEX vs terrain est le plus élevé.
- **Verbatims anonymisés** : 3 à 6 citations extraites des champs texte libres.
- **Plan d'action ajusté** : recommandations qui ciblent en priorité les zones de friction.

## User stories

1. En tant que **commanditaire de l'audit** ayant déjà reçu mon rapport solo, je veux pouvoir inviter 3 à 8 collègues à enrichir cet audit, pour disposer d'un diagnostic plus fiable et plus actionnable.
2. En tant qu'**invité**, je veux répondre rapidement et anonymement à un questionnaire court, sans créer de compte, pour que ma voix soit prise en compte sans charge administrative.
3. En tant que **commanditaire**, je veux suivre la progression des réponses (sans voir qui a répondu quoi), pour relancer les invités au besoin.
4. En tant que **commanditaire**, je veux recevoir un rapport étendu dans les 7 jours suivant la clôture, pour exploiter le diagnostic dans mes décisions de roadmap.
5. En tant que **client final lisant le rapport étendu**, je veux comprendre où les perceptions divergent dans mon entreprise, pour cibler en priorité les chantiers de réalignement.
6. En tant qu'**équipe Lunatech**, je veux que les audits étendus génèrent un signal commercial qualifié (engagement > mode solo) pour prioriser le suivi de ces leads.

## Acceptance criteria

1. Quand l'utilisateur termine son audit solo, la page de résultats explique l'intérêt de l'audit étendu (trianguler le ressenti AI de 3 à 8 collègues) et propose un accès clair vers la page "Audit étendu".
2. Le commanditaire peut saisir son email puis ajouter entre 3 et 8 lignes d'invitation (email + rôle attendu).
3. Chaque invité reçoit un email contenant un lien unique non devinable (UUID v4 minimum).
4. Le questionnaire des invités est une version raccourcie : 6 questions max, focus sur les dimensions Culture, Talent, Stratégie. Durée moyenne mesurée inférieure à 4 minutes.
5. Aucune donnée nominative invité n'est stockée après agrégation : seul le rôle déclaré est conservé.
6. Un commanditaire peut consulter une page de suivi montrant le compteur de réponses par rôle, sans accès aux réponses individuelles. La page liste aussi les liens d'invitation à partager soi-même (en complément de l'email automatique), sans exposer l'état "a répondu" par personne pour préserver l'anonymat.
7. Si au moins 3 invités ont répondu ou 7 jours sont écoulés depuis le lancement, le rapport étendu est généré automatiquement et envoyé par email au commanditaire.
8. Le rapport étendu contient les sections suivantes en plus du rapport solo : score de consensus, carte de chaleur 6×4, top 3 zones de friction, verbatims anonymisés, plan d'action ajusté.
9. Aucun lien individuel ne permet de retracer une réponse à une personne après agrégation (purge des emails et UUID 30 jours après envoi du rapport).
10. Le mode étendu reste gratuit et ne requiert toujours pas de création de compte côté commanditaire.

## Hors scope

- Authentification ou création de compte (toujours zéro friction).
- Module d'analyse qualitative automatisée des champs texte libres avec NLP avancé (V3 éventuel, V2 fait du verbatim extraction simple).
- Tableaux de bord temps réel pour le commanditaire (la page de suivi est statique, rechargée à la main).
- Notifications push ou SMS (uniquement email transactionnel pour V2).
- Comparaison inter-entreprises sur les scores de consensus (V3 quand on aura assez de données).
- Plus de 8 invités par audit (au-delà, on bascule sur une offre commerciale).
- Personnalisation du questionnaire invité par le commanditaire (questionnaire figé V2).

## Risques et questions ouvertes

- **Risque RGPD** : on traite des emails de personnes physiques. Mitigation : politique de purge stricte (30 jours), consentement explicite, mention claire que les réponses sont anonymisées dès agrégation. Décision attendue : valider la mention légale avec une checklist RGPD avant build.
- **Risque déliverabilité email** : nos emails transactionnels peuvent finir en spam si on les envoie depuis un domaine non vérifié. Mitigation : utiliser un service réputé (Postmark, AWS SES ou Resend) avec SPF, DKIM, DMARC configurés. Décision attendue : choisir le provider en phase plan.
- **Risque adoption** : le commanditaire trouve l'étape d'invitation trop lourde, abandonne. Mitigation : pré-remplir les rôles attendus, expliquer le bénéfice, montrer un exemple de carte de chaleur. Décision attendue : tester le funnel sur 5 commanditaires avant déploiement large.
- **Risque qualité agrégation** : avec seulement 3 répondants, l'écart-type est peu robuste statistiquement. Mitigation : afficher des intervalles de confiance et noter clairement le sample size. Décision attendue : définir le minimum viable et les warnings affichés dans le rapport.
- **Question ouverte** : faut-il permettre à l'invité de sauvegarder ses réponses en cours puis de revenir plus tard, ou impose-t-on une session unique ? Recommandation : session unique, formulaire en une page pour rester sous 4 minutes.
- **Question ouverte** : combien de questionnaires invités gratuits par entreprise par an ? Limite anti-abus à fixer. Recommandation : 1 audit étendu gratuit par SIREN par 6 mois.

## Références

- `specs/00-foundations/RESEARCH_BASE.md` : Sopra Steria 2025 (gap dirigeants vs managers), Hradecky 2023 (sociotechnique), arXiv 2502.15870 (perception individuelle).
- `specs/00-foundations/QUESTIONNAIRE.md` : questionnaire solo dont on dérivera la version invitée.
- `specs/00-foundations/SCORING.md` : scoring à étendre avec le score de consensus.
- Spec précédente : `specs/01-pdf-report` (rapport PDF, prérequis car on l'enrichit).
- NIST AI RMF, fonctions Govern et Measure, qui justifient le multi-stakeholder.

## Suite

Pour passer à la phase suivante, lancer `/plan 02` dans Claude Code une fois la spec 01 (rapport PDF) terminée.
