//! `listen`: the word heard, nothing shown; the learner recognises it.

use super::{Deck, Entry, Face, GradedBy, Subject, Template, TemplateSpec};

pub const SPEC: TemplateSpec = TemplateSpec {
    template: Template::Listen,
    subject: Subject::Word,
    deck: Deck::Words,
    entry: Entry::ReadStability(3.0),
    retention: 0.9,
    new_per_day: 20,
    graded_by: GradedBy::Learner,
    front: &[Face::Audio],
    back: &[Face::Term, Face::Reading, Face::Meaning, Face::Context],
};
