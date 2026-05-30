# Spec : Enrichissement réel via France Travail

**ID** : 07-france-travail-enrichment
**Auteur** : Nicolas
**Date** : 2026-05-30
**Statut** : draft

## Contexte

France Travail est annoncé comme une source de l'audit, présentée comme un signal fort de talent AI. L'idée est d'observer les offres d'emploi réellement publiées par l'entreprise pour objectiver sa dynamique de recrutement data et AI, indépendamment de ce qu'elle déclare. `specs/00-foundations/PUBLIC_DATA_SOURCES.md` en fait le coeur de la triangulation et lui accorde jusqu'à trente pour cent d'override de l'auto-déclaration sur la dimension Talents.

Or l'intégration n'est pas branchée. Le module `src/enrichment/france_travail.rs` est un squelette : la fonction `offers_for` retourne des signaux à zéro, le flux OAuth est un TODO, et même quand des identifiants sont présents aucun appel réseau n'est effectué. Concrètement, toute affirmation listant France Travail parmi les sources interrogées est aujourd'hui fausse.

Cette spec concerne l'équipe produit, l'ingénieur qui branchera la source et la cohérence entre la promesse faite au client et la réalité technique.

## Problème

Une source annoncée mais non opérationnelle crée deux problèmes. D'abord une promesse non tenue : le client croit que ses offres d'emploi ont été analysées alors qu'aucune requête n'a eu lieu. Ensuite une perte de valeur : le signal talent objectif, qui distingue cet audit du pur déclaratif, est absent du score. La dimension Talents repose donc entièrement sur l'auto-déclaration, sans le contrepoids externe prévu par la méthodologie.

L'API France Travail demande une authentification OAuth2 en client credentials, gratuite après enregistrement. Le squelette actuel prévoit cette mécanique mais ne l'implémente pas, et ne gère ni l'obtention du jeton, ni l'appel à la recherche d'offres, ni la dérivation des signaux, ni l'expiration du jeton.

## Solution proposée

L'enrichissement France Travail devient réellement opérationnel quand les identifiants sont configurés. Exprimé en termes de comportement attendu :

- Quand les identifiants France Travail sont présents, l'audit interroge l'API pour récupérer les offres d'emploi associées à l'entreprise et en dérive des signaux : volume d'offres, présence d'offres orientées data et AI, mots-clés techniques repérés. La recherche d'API a établi que l'endpoint n'accepte aucun filtre par SIRET ou SIREN. Le rattachement se fait donc en deux temps : recherche par nom de l'entreprise via le paramètre de mots-clés, puis filtrage côté client sur le SIRET présent dans la réponse, avec repli sur le nom normalisé. Voir `specs/00-foundations/api-research/france-travail.md`.
- Ces signaux alimentent la triangulation sur la dimension Talents, dans les limites de pondération déjà définies par la méthodologie, sans changer la formule.
- Quand les identifiants ne sont pas configurés, ou quand l'API échoue ou expire son quota, l'audit se dégrade proprement : la source est traitée comme non interrogée, le reste de l'audit continue, et aucun signal fictif n'est inventé. Cet état est distinct d'une interrogation réussie sans résultat.
- L'authentification OAuth2 en client credentials est gérée de bout en bout, jeton obtenu puis utilisé, et son expiration ne provoque ni crash ni blocage.

La spec ne prescrit pas l'implémentation. Le détail du flux OAuth, la mise en cache éventuelle du jeton, le choix exact des paramètres de recherche, le mapping des champs d'offre vers les signaux et l'intégration fine dans le scoring reviennent à la phase plan, en s'appuyant sur la recherche d'API préalable.

## User stories

1. En tant que **client audité**, je veux **que mes offres d'emploi publiques soient réellement analysées**, pour **que mon score de talent reflète ma dynamique de recrutement et pas seulement ma déclaration**.
2. En tant que **client**, je veux **que l'audit ne prétende pas avoir consulté France Travail s'il ne l'a pas fait**, pour **garder confiance dans l'honnêteté du rapport**.
3. En tant qu'**ingénieur produit**, je veux **un client France Travail authentifié et tolérant aux pannes**, pour **respecter la dégradation gracieuse sur tous les appels externes**.
4. En tant que **commercial Lunatech**, je veux **que le signal talent objectif promis soit effectivement livré**, pour **soutenir le différenciateur de triangulation**.

## Acceptance criteria

1. Quand les identifiants France Travail sont configurés, l'audit effectue une authentification OAuth2 en client credentials puis une requête de recherche d'offres pour l'entreprise auditée, et obtient une réponse exploitable.
2. À partir de la réponse, l'audit dérive au minimum le volume total d'offres, le nombre d'offres orientées data et AI, et la liste des mots-clés techniques repérés, sur la base des mots-clés déjà définis dans le module.
3. Les signaux dérivés alimentent la dimension Talents dans la limite de pondération définie par `specs/00-foundations/SCORING.md` et `specs/00-foundations/PUBLIC_DATA_SOURCES.md`, sans modifier la formule globale ni les poids des autres sources.
4. Quand les identifiants ne sont pas configurés, l'audit n'effectue aucun appel France Travail, traite la source comme non interrogée, et le reste de l'audit aboutit normalement.
5. Quand l'authentification ou l'appel échoue, expire ou dépasse le timeout, l'audit se dégrade proprement sans interruption, et n'invente aucun signal. L'état non interrogé ou en échec est distinct d'une interrogation réussie ayant renvoyé zéro offre.
6. L'appel respecte le timeout d'appel externe défini dans `CLAUDE.md` et n'effectue aucun appel bloquant sur le runtime async.
7. Le résultat de l'enrichissement France Travail est exposé dans le champ `enrichment` de l'audit de façon à permettre sa restitution par la section provenance, en distinguant interrogé avec résultat, interrogé sans résultat et non interrogé.
8. Un test vérifie le comportement sans identifiants, source non interrogée, et le comportement avec une réponse simulée, signaux correctement dérivés, sans dépendre du réseau réel.
9. Aucun secret n'est journalisé. Les identifiants et le jeton ne figurent pas dans les logs.

## Hors scope

- Restitution visuelle de la source dans le rapport, couverte par `specs/06-rapport-provenance-donnees/spec.md`. Cette spec se limite à produire le signal et à l'exposer dans `enrichment`.
- Modification des poids, formules ou seuils de maturité du scoring. Seule l'alimentation du signal Talents par une source réelle est concernée, dans les limites déjà prévues.
- Ajout d'autres sources ou refonte des sources existantes.
- Mise en cache persistante des offres entre deux audits. Une éventuelle mise en cache du jeton reste une décision de plan, bornée à la durée de vie du jeton.
- Recherche fine et exhaustive de toutes les offres historiques. La spec vise un signal représentatif, pas un moissonnage complet.

## Risques et questions ouvertes

- **Risque** : l'API France Travail peut limiter le débit ou exiger une validation de compte. | Mitigation : dégradation gracieuse obligatoire, la source non interrogée ne doit jamais bloquer l'audit. Documenter les quotas via `/research france-travail`.
- **Risque** : la correspondance entre entreprise auditée et offres peut être imparfaite, faux positifs ou faux négatifs. | Mitigation : la phase plan définit les paramètres de recherche et un seuil de confiance raisonnable.
- **Tranché** : la recherche par identifiant légal est impossible, l'API n'expose aucun filtre SIRET ou SIREN. On recherche par nom puis on rattache côté client sur le SIRET de la réponse, repli sur le nom normalisé. Le rattachement étant faillible, la phase plan définit un seuil de confiance et le traitement des offres non rattachées avec certitude.
- **Risque** : le jeton OAuth est court, environ vingt cinq minutes, et le scope exact requis est `api_offresdemploiv2 o2dsoffre`. | Mitigation : mise en cache du jeton sur sa durée de vie et renouvellement avant expiration, à concevoir en phase plan.
- **Risque** : l'API renvoie un code HTTP 206 Partial Content en cas de succès paginé, et le volume total se lit dans l'en-tête Content-Range, pas dans la longueur du tableau. | Mitigation : traiter 200 et 206 comme des succès, lire le volume dans l'en-tête, ne jamais traiter 206 comme une erreur.
- **Question** : comment traiter une entreprise sans aucune offre, signal de stagnation ou simple absence de données ? | Décision attendue : phase plan, en cohérence avec la distinction interrogé sans résultat de l'acceptance criteria 5.

## Références

- `src/enrichment/france_travail.rs` : squelette actuel, fonction `offers_for` stub, liste de mots-clés AI déjà définie, TODO du flux OAuth.
- `src/routes/enrich.rs` : orchestration parallèle des enrichissements et composition du blob `enrichment`.
- `src/config.rs` : champs `france_travail_base`, `france_travail_client_id`, `france_travail_client_secret` déjà présents.
- `specs/00-foundations/PUBLIC_DATA_SOURCES.md` : endpoint, signaux dérivés et pondération de France Travail.
- `specs/00-foundations/SCORING.md` : formule globale et limites d'override par les signaux externes.
- `specs/06-rapport-provenance-donnees/spec.md` : restitution de la provenance qui consommera ce signal.
- `CLAUDE.md` : dégradation gracieuse, timeout des appels externes, pas de unwrap en prod, pas d'em dash.

## Suite

Lancer d'abord `/research france-travail` pour documenter l'API avant le plan, puis `/plan` une fois cette spec relue et validée.
