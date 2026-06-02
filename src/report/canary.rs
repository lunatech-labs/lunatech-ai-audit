//! Canary de typographie et de sobriete (spec 03, T-03-26).
//!
//! Ce module ne porte pas de logique de production : il n'existe que pour
//! heberger une batterie de tests transverses qui verifient, sur les sources et
//! les sorties utilisateur, l'absence de typographie interdite par la regle
//! d'entreprise Lunatech (pas d'em dash, pas d'en dash, pas d'emoji).
//!
//! Couverture :
//! - (a) les catalogues `locales/fr.toml` ET `locales/en.toml` ne contiennent
//!   aucun em dash (U+2014) ni en dash (U+2013), lus en brut a la compilation ;
//! - (c) les corps email FR et EN rendus (html + texte) sont exempts d'em dash,
//!   d'en dash et d'emoji ;
//! - (d) aucune valeur du catalogue n'est vide (deja teste cote i18n, on n'y
//!   ajoute qu'un filet specifique aux sections de la spec 03) ;
//! - (parite) un PDF rendu en EN ne contient aucun mot-declencheur FR et un PDF
//!   FR aucun mot-declencheur EN (AC 13 / AC 31), via l'extracteur de texte
//!   /ToUnicode partage `report::pdf::pdf_text::texte_pdf`.
//!
//! Le canary "PDF FR rendu" (point b de T-03-26) vit dans le module de tests de
//! `report::pdf` pour reutiliser ce meme extracteur.

#[cfg(test)]
mod tests {
    use crate::email::templates::{
        render_bodies, render_invitation_bodies, InvitationContext, ReportLinkContext,
    };
    use crate::i18n::Locale;

    // Contenu brut des deux catalogues, capture a la compilation : on teste la
    // SOURCE telle qu'elle figure dans le depot, pas une version reserialisee.
    const FR_TOML: &str = include_str!("../../locales/fr.toml");
    const EN_TOML: &str = include_str!("../../locales/en.toml");

    // T-03-26 (a) : les deux fichiers de catalogue ne doivent contenir aucun
    // em dash (U+2014) ni en dash (U+2013). On lit le source brut : une valeur
    // introduite par inadvertance (copier coller depuis un traitement de texte)
    // serait captee ici avant meme tout rendu.
    #[test]
    fn t0326_a_aucun_em_dash_ni_en_dash_dans_les_toml() {
        for (nom, contenu) in [("fr.toml", FR_TOML), ("en.toml", EN_TOML)] {
            assert!(
                !contenu.contains('\u{2014}'),
                "em dash (U+2014) interdit dans locales/{nom}"
            );
            assert!(
                !contenu.contains('\u{2013}'),
                "en dash (U+2013) interdit dans locales/{nom}"
            );
        }
    }

    // Indique si un caractere est un emoji a interdire dans la sortie utilisateur.
    // Memes plages que le canary PDF (report::pdf) : U+1F300..=U+1FAFF et
    // U+2600..=U+27BF. Le signe moins typographique U+2212 n'y figure pas.
    fn est_emoji(c: char) -> bool {
        let u = c as u32;
        (0x1_F300..=0x1_FAFF).contains(&u) || (0x2600..=0x27BF).contains(&u)
    }

    // Contexte de rendu d'email fige (donnees inertes), suffisant pour exercer le
    // chrome des templates dans les deux langues.
    fn contexte() -> ReportLinkContext<'static> {
        ReportLinkContext {
            company_name: "Acme",
            link: "http://localhost:3000/rapport/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            reference: "LUNA-20260530-7K2QF3",
            expires_on: "30 juin 2026",
        }
    }

    // T-03-26 (c) : les quatre rendus (html + texte, FR + EN) des corps email
    // sont exempts d'em dash, d'en dash et d'emoji. On rend via la fonction
    // publique render_bodies pour tester la sortie reelle, pas les templates bruts.
    #[test]
    fn t0326_c_corps_email_fr_et_en_sans_em_dash_en_dash_ni_emoji() {
        for locale in [Locale::Fr, Locale::En] {
            let (html, text) = render_bodies(locale, &contexte())
                .unwrap_or_else(|e| panic!("rendu des corps email {locale} echoue : {e:?}"));
            for (genre, corps) in [("html", &html), ("texte", &text)] {
                assert!(
                    !corps.contains('\u{2014}'),
                    "em dash (U+2014) interdit dans le corps {genre} {locale}"
                );
                assert!(
                    !corps.contains('\u{2013}'),
                    "en dash (U+2013) interdit dans le corps {genre} {locale}"
                );
                let emoji: Vec<char> = corps.chars().filter(|c| est_emoji(*c)).collect();
                assert!(
                    emoji.is_empty(),
                    "emoji(s) interdit(s) dans le corps {genre} {locale} : {emoji:?}"
                );
            }
        }
    }

    // Spec 02, T-02-16 : les quatre rendus de l'email d'invitation (html + texte,
    // FR + EN) sont eux aussi exempts d'em dash, d'en dash et d'emoji. On etend
    // ici le canary email a la nouvelle famille de templates d'invitation.
    #[test]
    fn t0216_corps_invitation_fr_et_en_sans_em_dash_en_dash_ni_emoji() {
        let ctx = InvitationContext {
            link: "http://localhost:3000/invite/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            deadline: "30/06/2026",
        };
        for locale in [Locale::Fr, Locale::En] {
            let (html, text) = render_invitation_bodies(locale, &ctx)
                .unwrap_or_else(|e| panic!("rendu de l'invitation {locale} echoue : {e:?}"));
            for (genre, corps) in [("html", &html), ("texte", &text)] {
                assert!(
                    !corps.contains('\u{2014}'),
                    "em dash (U+2014) interdit dans l'invitation {genre} {locale}"
                );
                assert!(
                    !corps.contains('\u{2013}'),
                    "en dash (U+2013) interdit dans l'invitation {genre} {locale}"
                );
                let emoji: Vec<char> = corps.chars().filter(|c| est_emoji(*c)).collect();
                assert!(
                    emoji.is_empty(),
                    "emoji(s) interdit(s) dans l'invitation {genre} {locale} : {emoji:?}"
                );
            }
        }
    }

    // T-03-26 (d) : aucune valeur des sections de catalogue propres a la spec 03
    // (cta, email, results_page, errors) n'est vide. La parite des cles FR/EN et
    // l'absence globale de chaine vide sont deja testees dans i18n::catalog ; on
    // ne duplique pas, on cible ici un filet specifique aux sections du rapport
    // client pour attraper une regression locale a la spec 03.
    #[test]
    fn t0326_d_sections_spec03_sans_valeur_vide() {
        let catalog = crate::i18n::Catalog::global();
        for locale in [Locale::Fr, Locale::En] {
            let s = catalog.get(locale);
            let mut paires: Vec<(&str, &str)> = vec![
                ("cta.title", &s.cta.title),
                ("cta.intro", &s.cta.intro),
                ("cta.modality1_label", &s.cta.modality1_label),
                ("cta.modality1_desc", &s.cta.modality1_desc),
                ("cta.modality2_label", &s.cta.modality2_label),
                ("cta.modality2_desc", &s.cta.modality2_desc),
                ("cta.modality3_label", &s.cta.modality3_label),
                ("cta.modality3_desc", &s.cta.modality3_desc),
                ("cta.contact_line", &s.cta.contact_line),
                ("cta.reference_line", &s.cta.reference_line),
                ("cta.legal_note", &s.cta.legal_note),
                ("email.subject", &s.email.subject),
                ("email.greeting", &s.email.greeting),
                ("email.intro", &s.email.intro),
                ("email.cta", &s.email.cta),
                ("email.expires", &s.email.expires),
                ("email.signature", &s.email.signature),
                ("errors.audit_incomplete", &s.errors.audit_incomplete),
                ("errors.token_expired", &s.errors.token_expired),
                ("errors.token_not_found", &s.errors.token_not_found),
            ];
            for (chemin, valeur) in paires.drain(..) {
                assert!(
                    !valeur.trim().is_empty(),
                    "valeur de catalogue vide : {chemin} en locale {locale}"
                );
            }
        }
    }

    // --- Canary de PARITE des langues dans le PDF rendu (AC 13 / AC 31) ---------
    //
    // Le rendu n'est plus epingle FR : un PDF EN doit etre integralement EN et un
    // PDF FR integralement FR, sans melange. On rend une fixture dans chaque locale,
    // on extrait le texte visible (via pdf_text::texte_pdf) et on asserte l'absence
    // des mots-declencheurs de l'AUTRE langue. On exclut volontairement les mots
    // identiques aux deux langues (noms propres Lunatech/Cisco/NIST, "Infrastructure",
    // "Culture", "Data" ambigu) pour ne pas produire de faux positifs.

    use crate::config::AppConfig;
    use crate::models::{Assessment, DimensionScores, MaturityLevel, Score};
    use crate::report::pdf::pdf_text::texte_pdf;
    use crate::report::ReportData;
    use crate::scoring::recommendations;

    // Assessment complet et realiste : declenche les six dimensions, un cas
    // d'usage et un plan d'action non vide, pour exercer tout le chrome du PDF.
    fn assessment_complet() -> Assessment {
        Assessment {
            id: "canary-1".into(),
            siren: "123456789".into(),
            company_name: "Acme".into(),
            naf_code: Some("62.01Z".into()),
            size_bucket: Some("PE".into()),
            answers: serde_json::json!({
                "q3_stage": "pilote",
                "q4_roadmap": "oui",
                "q5_data": "partielles",
                "q6_stack": "cloud",
                "q7_talents": "interne",
                "q8_governance": "charte",
                "q9_culture": "ouverte",
                "q10_budget": "alloue",
                "q12_usecase": "Automatiser le support client.",
                "q13_data": "a_nettoyer",
                "q14_sponsor": "comex",
                "q15_horizon": "3_6"
            }),
            enrichment: serde_json::json!({}),
            email: None,
            consent_recontact: false,
            created_at: Some(
                chrono::DateTime::parse_from_rfc3339("2026-05-30T12:00:00+00:00")
                    .expect("date de test valide")
                    .with_timezone(&chrono::Utc),
            ),
            completed_at: Some(
                chrono::DateTime::parse_from_rfc3339("2026-05-30T12:00:00+00:00")
                    .expect("date de test valide")
                    .with_timezone(&chrono::Utc),
            ),
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    // Score volontairement bas sur toutes les dimensions : declenche toutes les
    // recommandations (donc tous les badges d'effort) pour exercer leur libelle.
    fn score_bas() -> Score {
        let dims = DimensionScores {
            strategy: 20.0,
            data: 25.0,
            infrastructure: 30.0,
            talent: 35.0,
            governance: 15.0,
            culture: 40.0,
        };
        Score {
            global: 28.0,
            level: MaturityLevel::from_score(28.0),
            by_dimension: dims,
            gap_perception: 8.0,
            score_self: 36.0,
            score_external: 28.0,
            score_usecase: 55.0,
        }
    }

    // Rend le PDF d'une fixture dans la locale demandee et en extrait le texte.
    fn texte_du_pdf(locale: Locale) -> String {
        let config = AppConfig::for_tests();
        let assessment = assessment_complet();
        let score = score_bas();
        let recs = recommendations(&assessment, &score, locale);
        let data = ReportData::build(&config, &assessment, &score, &recs, None, locale)
            .unwrap_or_else(|e| panic!("build ReportData {locale} echoue : {e:?}"));
        let pdf = crate::report::pdf::build(&data)
            .unwrap_or_else(|e| panic!("build PDF {locale} echoue : {e:?}"));
        texte_pdf(&pdf)
    }

    // Mots FR caracteristiques qui ne doivent JAMAIS apparaitre dans un PDF EN.
    // On evite les mots identiques aux deux langues (Infrastructure, Culture,
    // Data ambigu, noms propres). Les accents sont restitues par texte_pdf. Les
    // tokens courts sont bordes d'espaces pour ne pas matcher un mot EN qui les
    // contient ("mai" dans "main", "ans" dans "plans").
    const DECLENCHEURS_FR: &[&str] = &[
        "Stratégie",
        "Données",
        "Méthodologie",
        "Référence",
        "Niveau",
        "Optimisé",
        "Reproductible",
        "Défini",
        "Secteur",
        "Effectif",
        "Anciennete",
        "Siège",
        "partiel",
        "faible",
        "moyen",
        "élevé",
        "sur 100",
        " ans ",
        " mai ",
        " juin ",
        " janvier ",
        "entreprise",
    ];

    // Mots EN caracteristiques qui ne doivent JAMAIS apparaitre dans un PDF FR.
    // On exclut les ambigus identiques au FR : "Reference" (catalogue FR ET EN ont
    // "Reference" pour footer_reference) et "Strategy" (present dans le nom propre
    // non traduit "Lunatech AI Strategy Sprint", rendu dans les deux langues).
    const DECLENCHEURS_EN: &[&str] = &[
        "Methodology",
        "Level",
        "Optimized",
        "Reproducible",
        "Defined",
        "Sector",
        "Workforce",
        "Seniority",
        "partial",
        " low ",
        " medium ",
        " high ",
        "out of 100",
        " years",
    ];

    // AC 13 : un PDF EN ne contient aucun mot-declencheur FR. C'est le critere
    // d'acceptation du lot (parite des langues, aucun melange).
    #[test]
    #[serial_test::serial(typst)]
    fn pdf_en_sans_mot_francais() {
        let texte = texte_du_pdf(Locale::En);
        let restes: Vec<&str> = DECLENCHEURS_FR
            .iter()
            .copied()
            .filter(|mot| texte.contains(mot))
            .collect();
        assert!(
            restes.is_empty(),
            "mots FR residuels dans le PDF EN : {restes:?}"
        );
    }

    // AC 31 : un PDF FR ne contient aucun mot-declencheur EN (symetrie).
    #[test]
    #[serial_test::serial(typst)]
    fn pdf_fr_sans_mot_anglais() {
        let texte = texte_du_pdf(Locale::Fr);
        let restes: Vec<&str> = DECLENCHEURS_EN
            .iter()
            .copied()
            .filter(|mot| texte.contains(mot))
            .collect();
        assert!(
            restes.is_empty(),
            "mots EN residuels dans le PDF FR : {restes:?}"
        );
    }
}
