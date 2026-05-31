//! Audit etendu multi-repondants (spec 02).
//!
//! Le commanditaire d'un audit solo deja termine lance une campagne
//! d'invitation. Chaque invite recoit un lien anonyme et repond a un
//! questionnaire raccourci de 6 questions, derive du questionnaire solo
//! (focus Strategie, Talent, Culture). Les reponses sont rattachees au seul
//! `role`, jamais a l'email ni au token apres agregation (dissociation RGPD,
//! voir `migrations/0005_add_extended_audit.sql`).
//!
//! Ce module porte le domaine et les acces base. La logique metier de
//! creation orchestree, le scoring de consensus, le declencheur et la purge
//! sont ajoutes par les taches suivantes de la spec 02.
//!
//! Voir `specs/02-multi-respondent/plan.md`.

pub mod antiabuse;
pub mod campaign;
pub mod consensus;
pub mod invitation;
pub mod purge;
pub mod questionnaire;
pub mod response;
pub mod trigger;
pub mod verbatim;

pub use campaign::{Campaign, CampaignState};
pub use consensus::{compute_consensus, ConsensusScores, DimensionConsensus, Friction};
pub use invitation::{Invitation, Role};
pub use questionnaire::{InviteeQuestion, QuestionKind, INVITEE_QUESTIONS};
pub use response::ExtendedResponse;
pub use verbatim::{extract_verbatims, Verbatim};
