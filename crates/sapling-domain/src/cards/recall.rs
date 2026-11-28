//! `recall`: the meaning; the learner produces the term.

use super::{Deck, Entry, Face, GradedBy, Subject, Template, TemplateSpec};

pub const SPEC: TemplateSpec = TemplateSpec {
    template: Template::Recall,
    subject: Subject::Word,
    deck: Deck::Words,
    entry: Entry::ReadStability(7.0),
    retention: 0.9,
    new_per_day: 20,
    graded_by: GradedBy::Learner,
    front: &[Face::Meaning],
    back: &[Face::Term, Face::Reading, Face::Audio, Face::Context],
};
