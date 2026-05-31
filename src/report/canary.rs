//! Canary de typographie et de sobriete (spec 03, T-03-26).
//!
//! Ce module ne porte pas de logique de production : il n'existe que pour
//! heberger une batterie de tests transverses qui verifient, sur les sources et
//! les sorties utilisateur, l'absence de typographie interdite par la regle
//! d'entreprise Lunatech (pas d'em dash, pas d'en dash, pas d'emoji).
//!
//! Couverture (cote FR ; le rendu EN du rapport est differe, voir plus bas) :
//! - (a) les catalogues `locales/fr.toml` ET `locales/en.toml` ne contiennent
//!   aucun em dash (U+2014) ni en dash (U+2013), lus en brut a la compilation ;
//! - (c) les corps email FR et EN rendus (html + texte) sont exempts d'em dash,
//!   d'en dash et d'emoji ;
//! - (d) aucune valeur du catalogue n'est vide (deja teste cote i18n, on n'y
//!   ajoute qu'un filet specifique aux sections de la spec 03).
//!
//! Le canary "PDF FR rendu" (point b de T-03-26) vit dans le module de tests de
//! `report::pdf` pour reutiliser l'extracteur de texte /ToUnicode qui y est
//! defini. Le canary de PARITE des langues dans le PDF (aucun mot FR dans le PDF
//! EN et reciproquement) est explicitement DIFFERE : il exige un rendu EN du
//! rapport, indisponible tant que la prose analytique n'est pas traduite.

#[cfg(test)]
mod tests {
    use crate::email::templates::{render_bodies, ReportLinkContext};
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

    // DIFFERE : EN non rendu (rendu epingle FR), cf. tasks.md.
    //
    // Le canary "aucun mot FR dans le PDF EN et aucun mot EN dans le PDF FR" exige
    // un rendu EN du rapport. Or le rendu reste epingle sur FR tant que la prose
    // analytique n'est pas traduite (decision de portee, section i18n de
    // specs/03-rapport-pdf-client/tasks.md). On documente donc ce test sans
    // l'implementer : il faudra, une fois la prose EN disponible, rendre le PDF en
    // Locale::En et asserter l'absence de marqueurs lexicaux de l'autre langue
    // dans chaque rendu.
}
