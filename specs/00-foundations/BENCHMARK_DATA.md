# Benchmarks sectoriels

## V1 - hardcodé

Le fichier `data/benchmarks.json` contient des percentiles (p25, p50, p75) par croisement secteur NAF + tranche d'effectif. Données dérivées de :

- Cisco AI Readiness Index 2025 (segmentation par taille d'entreprise et secteur)
- Sopra Steria UK Survey 2025 (200 dirigeants)
- France Num - Indicateurs de transformation digitale des entreprises françaises
- Eurostat - ICT usage in enterprises

## Sections NAF couvertes en V1

Toutes les sections NAF de A à U, avec un focus sur :
- C (Industrie manufacturière)
- F (Construction)
- G (Commerce)
- H (Transport et logistique)
- J (Information et communication)
- K (Activités financières et assurance)
- M (Activités spécialisées scientifiques et techniques)
- N (Services administratifs et de soutien)
- Q (Santé humaine et action sociale)

## Tranches d'effectif (INSEE)

- TPE : < 10
- PE : 10 à 49
- ME : 50 à 249
- ETI : 250 à 4999
- GE : 5000+

## Structure JSON

```json
{
  "version": "2026-Q2",
  "sources": ["Cisco AIRI 2025", "Sopra Steria 2025", "France Num", "Eurostat"],
  "benchmarks": [
    {
      "naf_section": "J",
      "size_bucket": "ME",
      "sample_size": 156,
      "scores": {
        "global": { "p25": 38, "p50": 52, "p75": 67 },
        "strategy": { "p25": 35, "p50": 50, "p75": 70 },
        "data": { "p25": 40, "p50": 55, "p75": 72 },
        "infrastructure": { "p25": 45, "p50": 60, "p75": 75 },
        "talent": { "p25": 30, "p50": 50, "p75": 68 },
        "governance": { "p25": 25, "p50": 40, "p75": 60 },
        "culture": { "p25": 40, "p50": 55, "p75": 70 }
      }
    }
  ]
}
```

## V2 - benchmark interne

Une fois 100+ audits anonymisés collectés, on recalcule trimestriellement nos propres percentiles. Procédure :

1. Job cron quotidien qui anonymise les audits complétés (suppression SIREN et email).
2. Agrégation par section NAF + tranche d'effectif.
3. Si sample_size >= 30, on remplace le benchmark hardcodé par celui calculé.
4. Sinon, on garde le hardcodé et on annote `sample_size_internal: N`.

Cette mécanique fait que plus l'outil est utilisé, plus il devient précis. Argument commercial pour Lunatech.

## V3 - benchmark européen

Quand on aura assez de données, on segmente aussi par pays (FR, NL, BE, DE) pour aligner avec la zone de chalandise de Lunatech.
