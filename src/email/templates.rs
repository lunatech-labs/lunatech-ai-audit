//! Rendu des corps HTML et texte de l'email de partage (spec 03, T-03-22).
//!
//! Un jeu de templates Askama par langue (`templates/email/<locale>/`), structure
//! identique entre FR et EN, seules les chaines diffèrent. Le sujet n'est pas un
//! template Askama : il est resolu en Rust depuis le `Catalog` (voir [`subject`]).
//!
//! Aucun em dash ni emoji n'est introduit ici.
//!
//! Voir `specs/03-rapport-pdf-client/plan.md`, section "Lecture par Askama (emails)".

use askama::Template;

use crate::error::AppResult;
use crate::i18n::{Catalog, Locale};

/// Contexte commun de rendu d'un email de lien de rapport.
///
/// Les champs sont des emprunts pour eviter toute copie inutile au rendu.
pub struct ReportLinkContext<'a> {
    /// Raison sociale de l'entreprise, utilisee dans la salutation.
    pub company_name: &'a str,
    /// URL complete tokenisee vers le rapport (`{base_url}/rapport/{token}`).
    pub link: &'a str,
    /// Numero de reference imprime dans le rapport (AC #26), ex `LUNA-20260530-7K2QF3`.
    pub reference: &'a str,
    /// Date d'expiration lisible, ex `30 juin 2026`.
    pub expires_on: &'a str,
}

#[derive(Template)]
#[template(path = "email/fr/report_link.html.askama", escape = "html")]
struct ReportLinkHtmlFr<'a> {
    company_name: &'a str,
    link: &'a str,
    reference: &'a str,
    expires_on: &'a str,
}

#[derive(Template)]
#[template(path = "email/fr/report_link.txt.askama", escape = "none")]
struct ReportLinkTextFr<'a> {
    company_name: &'a str,
    link: &'a str,
    reference: &'a str,
    expires_on: &'a str,
}

#[derive(Template)]
#[template(path = "email/en/report_link.html.askama", escape = "html")]
struct ReportLinkHtmlEn<'a> {
    company_name: &'a str,
    link: &'a str,
    reference: &'a str,
    expires_on: &'a str,
}

#[derive(Template)]
#[template(path = "email/en/report_link.txt.askama", escape = "none")]
struct ReportLinkTextEn<'a> {
    company_name: &'a str,
    link: &'a str,
    reference: &'a str,
    expires_on: &'a str,
}

/// Rend les corps HTML et texte de l'email selon la locale.
///
/// Renvoie le couple `(html, texte)`. Les deux versions sont rendues a partir des
/// templates du dossier de la locale, garantissant une structure identique.
pub fn render_bodies(locale: Locale, ctx: &ReportLinkContext<'_>) -> AppResult<(String, String)> {
    let (html, text) = match locale {
        Locale::Fr => {
            let html = ReportLinkHtmlFr {
                company_name: ctx.company_name,
                link: ctx.link,
                reference: ctx.reference,
                expires_on: ctx.expires_on,
            }
            .render()?;
            let text = ReportLinkTextFr {
                company_name: ctx.company_name,
                link: ctx.link,
                reference: ctx.reference,
                expires_on: ctx.expires_on,
            }
            .render()?;
            (html, text)
        }
        Locale::En => {
            let html = ReportLinkHtmlEn {
                company_name: ctx.company_name,
                link: ctx.link,
                reference: ctx.reference,
                expires_on: ctx.expires_on,
            }
            .render()?;
            let text = ReportLinkTextEn {
                company_name: ctx.company_name,
                link: ctx.link,
                reference: ctx.reference,
                expires_on: ctx.expires_on,
            }
            .render()?;
            (html, text)
        }
    };
    Ok((html, text))
}

/// Resout le sujet de l'email depuis le catalogue, en interpolant la reference.
///
/// Le gabarit `email.subject` contient le marqueur `{reference}` (AC #26).
pub fn subject(locale: Locale, reference: &str) -> String {
    Catalog::global()
        .get(locale)
        .email
        .subject
        .replace("{reference}", reference)
}

/// Contexte de rendu de l'email d'invitation a l'audit etendu (spec 02, T-02-16).
///
/// Le lien est le lien anonyme `{base_url}/invite/{token}` ; `deadline` est la
/// date limite de reponse deja formatee (ex `30/06/2026`). Pas de donnee
/// nominative de l'invite ici : l'email destinataire est porte par
/// `OutgoingEmail`, pas par le corps.
pub struct InvitationContext<'a> {
    /// Lien anonyme vers le questionnaire invite (`{base_url}/invite/{token}`).
    pub link: &'a str,
    /// Date limite de reponse, deja formatee et lisible.
    pub deadline: &'a str,
}

#[derive(Template)]
#[template(path = "email/fr/invitation.html.askama", escape = "html")]
struct InvitationHtmlFr<'a> {
    link: &'a str,
    deadline: &'a str,
}

#[derive(Template)]
#[template(path = "email/fr/invitation.txt.askama", escape = "none")]
struct InvitationTextFr<'a> {
    link: &'a str,
    deadline: &'a str,
}

#[derive(Template)]
#[template(path = "email/en/invitation.html.askama", escape = "html")]
struct InvitationHtmlEn<'a> {
    link: &'a str,
    deadline: &'a str,
}

#[derive(Template)]
#[template(path = "email/en/invitation.txt.askama", escape = "none")]
struct InvitationTextEn<'a> {
    link: &'a str,
    deadline: &'a str,
}

/// Rend les corps HTML et texte de l'email d'invitation selon la locale.
///
/// Structure identique a [`render_bodies`] : un jeu de templates par langue,
/// seules les chaines diffèrent. Renvoie le couple `(html, texte)`.
pub fn render_invitation_bodies(
    locale: Locale,
    ctx: &InvitationContext<'_>,
) -> AppResult<(String, String)> {
    let (html, text) = match locale {
        Locale::Fr => {
            let html = InvitationHtmlFr {
                link: ctx.link,
                deadline: ctx.deadline,
            }
            .render()?;
            let text = InvitationTextFr {
                link: ctx.link,
                deadline: ctx.deadline,
            }
            .render()?;
            (html, text)
        }
        Locale::En => {
            let html = InvitationHtmlEn {
                link: ctx.link,
                deadline: ctx.deadline,
            }
            .render()?;
            let text = InvitationTextEn {
                link: ctx.link,
                deadline: ctx.deadline,
            }
            .render()?;
            (html, text)
        }
    };
    Ok((html, text))
}

/// Resout le sujet de l'email d'invitation depuis le catalogue (`extended`).
pub fn invitation_subject(locale: Locale) -> String {
    Catalog::global()
        .get(locale)
        .extended
        .invitation_subject
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifie l'absence des codepoints em dash (U+2014) et en dash (U+2013) ainsi
    /// que de toute emoji (plage symboles supplementaires U+1F300 et au dela).
    fn sans_em_dash_ni_emoji(s: &str) {
        assert!(!s.contains('\u{2014}'), "em dash interdit : {s}");
        assert!(!s.contains('\u{2013}'), "en dash interdit : {s}");
        assert!(
            !s.chars().any(|c| c as u32 >= 0x1_F300),
            "emoji interdit : {s}"
        );
    }

    fn contexte() -> ReportLinkContext<'static> {
        ReportLinkContext {
            company_name: "Acme",
            link: "http://localhost:3000/rapport/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            reference: "LUNA-20260530-7K2QF3",
            expires_on: "30 juin 2026",
        }
    }

    #[test]
    fn rendu_fr_html_et_texte() {
        let (html, text) = render_bodies(Locale::Fr, &contexte()).expect("rendu FR");
        for body in [&html, &text] {
            assert!(body.contains("LUNA-20260530-7K2QF3"), "reference absente");
            assert!(
                body.contains("/rapport/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
                "lien complet absent"
            );
            assert!(body.contains("30 jours"), "mention 30 jours absente");
            assert!(body.contains("30 juin 2026"), "date d'expiration absente");
            sans_em_dash_ni_emoji(body);
        }
    }

    #[test]
    fn rendu_en_html_et_texte() {
        let (html, text) = render_bodies(Locale::En, &contexte()).expect("rendu EN");
        for body in [&html, &text] {
            assert!(body.contains("LUNA-20260530-7K2QF3"), "reference absente");
            assert!(body.contains("30 days"), "mention 30 days absente");
            sans_em_dash_ni_emoji(body);
        }
    }

    fn contexte_invitation() -> InvitationContext<'static> {
        InvitationContext {
            link: "http://localhost:3000/invite/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            deadline: "30/06/2026",
        }
    }

    #[test]
    fn rendu_invitation_fr_html_et_texte() {
        let (html, text) =
            render_invitation_bodies(Locale::Fr, &contexte_invitation()).expect("rendu FR");
        for body in [&html, &text] {
            assert!(
                body.contains("/invite/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
                "lien d'invitation absent"
            );
            assert!(body.contains("3 minutes"), "mention 3 minutes absente");
            assert!(body.contains("anonyme"), "mention d'anonymat absente");
            assert!(body.contains("30/06/2026"), "date limite absente");
            sans_em_dash_ni_emoji(body);
        }
    }

    #[test]
    fn rendu_invitation_en_html_et_texte() {
        let (html, text) =
            render_invitation_bodies(Locale::En, &contexte_invitation()).expect("rendu EN");
        for body in [&html, &text] {
            assert!(body.contains("3 minutes"), "mention 3 minutes absente");
            assert!(body.contains("anonymous"), "mention d'anonymat absente");
            assert!(
                !body.contains("Bonjour"),
                "le corps EN ne doit pas contenir de marqueur FR"
            );
            sans_em_dash_ni_emoji(body);
        }
    }

    #[test]
    fn sujet_invitation_par_locale() {
        assert_eq!(
            invitation_subject(Locale::Fr),
            "Votre avis sur la maturite AI de votre entreprise"
        );
        assert_eq!(
            invitation_subject(Locale::En),
            "Your view on your company AI maturity"
        );
    }

    #[test]
    fn sujet_interpole_la_reference() {
        let fr = subject(Locale::Fr, "LUNA-20260530-7K2QF3");
        assert!(fr.starts_with("Votre rapport"), "sujet FR : {fr}");
        assert!(fr.contains("LUNA-20260530-7K2QF3"));
        assert!(!fr.contains("{reference}"));

        let en = subject(Locale::En, "LUNA-20260530-7K2QF3");
        assert!(
            en.starts_with("Your AI Readiness report"),
            "sujet EN : {en}"
        );
        assert!(en.contains("LUNA-20260530-7K2QF3"));
    }
}
