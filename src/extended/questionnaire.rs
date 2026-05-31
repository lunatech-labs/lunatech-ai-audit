//! Questionnaire invite raccourci (sous-ensemble fige V2).
//!
//! 6 questions maximum, focus Strategie, Talent, Culture (AC #4). On reutilise
//! les identifiants et les baremes du questionnaire solo plutot que d'inventer
//! un format parallele : ainsi le scoring d'une reponse invite est directement
//! comparable au solo (via `scoring::dimensions`, meme echelle).
//!
//! Selection figee, derivee du solo (`specs/00-foundations/QUESTIONNAIRE.md`) :
//!
//! | # | Source solo  | Dimension | Type   |
//! |---|--------------|-----------|--------|
//! | 1 | q3_stage     | Strategie | select |
//! | 2 | q4_roadmap   | Strategie | slider |
//! | 3 | q7_talents   | Talent    | slider |
//! | 4 | q9_culture   | Culture   | slider |
//! | 5 | q11_obstacle | Culture   | select |
//! | 6 | (libre)      | Culture   | libre  |
//!
//! Les 5 premieres referencent un identifiant de question solo reel (verifie
//! par un test). La 6e est un champ libre court (160 caracteres) qui alimente
//! l'extraction de verbatims.
//!
//! Voir `specs/02-multi-respondent/plan.md`, section "Questionnaire invite
//! raccourci".

/// Longueur maximale du champ texte libre (verbatims). Bornee pour limiter le
/// risque de PII (voir "Risques et arbitrages" du plan).
pub const FREE_TEXT_MAX_LEN: usize = 160;

/// Identifiant interne du champ texte libre (pas une question solo).
pub const FREE_TEXT_ID: &str = "free_text";

/// Pilier de maturite Cisco AI Readiness Index.
///
/// Le questionnaire invite raccourci ne couvre que Strategie, Talent et
/// Culture (AC #4). Les autres piliers sont conserves pour permettre au
/// scoring de consensus de batir une grille 6x4 complete (T-02-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dimension {
    Strategy,
    Data,
    Infrastructure,
    Talent,
    Governance,
    Culture,
}

/// Type de saisie d'une question invite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestionKind {
    /// Slider 1 a 5, score via `scoring::dimensions::slider`.
    Slider,
    /// Choix unique parmi des options figees (meme bareme que le solo).
    Select,
    /// Champ texte libre (verbatims), non score.
    Libre,
}

/// Une question du questionnaire invite raccourci.
#[derive(Debug, Clone, Copy)]
pub struct InviteeQuestion {
    /// Identifiant de la reponse. Pour les questions non libres, c'est
    /// l'identifiant de la question solo reutilisee (ex `q3_stage`), ce qui
    /// garantit un scoring aligne. Pour le champ libre, c'est `FREE_TEXT_ID`.
    pub id: &'static str,
    /// Intitule court affiche a l'invite (FR).
    pub label: &'static str,
    pub kind: QuestionKind,
    pub dimension: Dimension,
}

/// Les 6 questions figees du questionnaire invite raccourci.
///
/// 5 questions derivees du solo plus 1 champ libre. Mappees aux dimensions
/// Strategie, Talent et Culture.
pub const INVITEE_QUESTIONS: [InviteeQuestion; 6] = [
    InviteeQuestion {
        id: "q3_stage",
        label: "Stade actuel d'adoption AI percu",
        kind: QuestionKind::Select,
        dimension: Dimension::Strategy,
    },
    InviteeQuestion {
        id: "q4_roadmap",
        label: "Existence d'une roadmap AI a 12 mois",
        kind: QuestionKind::Slider,
        dimension: Dimension::Strategy,
    },
    InviteeQuestion {
        id: "q7_talents",
        label: "Competences AI dans l'entreprise",
        kind: QuestionKind::Slider,
        dimension: Dimension::Talent,
    },
    InviteeQuestion {
        id: "q9_culture",
        label: "Adoption de l'AI au quotidien",
        kind: QuestionKind::Slider,
        dimension: Dimension::Culture,
    },
    InviteeQuestion {
        id: "q11_obstacle",
        label: "Principal obstacle percu",
        kind: QuestionKind::Select,
        dimension: Dimension::Culture,
    },
    InviteeQuestion {
        id: FREE_TEXT_ID,
        label: "Un frein ou un signal en quelques mots",
        kind: QuestionKind::Libre,
        dimension: Dimension::Culture,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Identifiants des questions solo reutilisables (presents dans
    /// `templates/questionnaire.html` et `scoring::dimensions`). Le champ libre
    /// n'en fait pas partie.
    const SOLO_IDS: &[&str] = &[
        "q3_stage",
        "q4_roadmap",
        "q7_talents",
        "q9_culture",
        "q11_obstacle",
    ];

    #[test]
    fn exactement_six_questions() {
        assert_eq!(INVITEE_QUESTIONS.len(), 6);
    }

    #[test]
    fn exactement_une_question_libre() {
        let libres = INVITEE_QUESTIONS
            .iter()
            .filter(|q| q.kind == QuestionKind::Libre)
            .count();
        assert_eq!(libres, 1, "une seule question libre attendue");
    }

    #[test]
    fn dimensions_limitees_a_strategie_talent_culture() {
        for q in INVITEE_QUESTIONS.iter() {
            assert!(
                matches!(
                    q.dimension,
                    Dimension::Strategy | Dimension::Talent | Dimension::Culture
                ),
                "dimension hors scope pour {}: {:?}",
                q.id,
                q.dimension
            );
        }
        // Les trois dimensions cibles sont effectivement couvertes.
        let dims: Vec<Dimension> = INVITEE_QUESTIONS.iter().map(|q| q.dimension).collect();
        assert!(dims.contains(&Dimension::Strategy));
        assert!(dims.contains(&Dimension::Talent));
        assert!(dims.contains(&Dimension::Culture));
    }

    #[test]
    fn questions_non_libres_referencent_un_id_solo_valide() {
        for q in INVITEE_QUESTIONS.iter() {
            if q.kind == QuestionKind::Libre {
                assert_eq!(q.id, FREE_TEXT_ID, "le champ libre porte FREE_TEXT_ID");
            } else {
                assert!(
                    SOLO_IDS.contains(&q.id),
                    "{} doit referencer un id de question solo valide",
                    q.id
                );
            }
        }
    }

    #[test]
    fn le_champ_libre_est_borne_a_160_caracteres() {
        assert_eq!(FREE_TEXT_MAX_LEN, 160);
    }
}
