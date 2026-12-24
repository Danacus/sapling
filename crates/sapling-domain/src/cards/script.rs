//! `script`: the term in its script alone; the learner reads it without help.
//! Only a word with a reading to hide has one.

use super::{Deck, Entry, Face, GradedBy, Subject, Template, TemplateSpec};

pub const SPEC: TemplateSpec = TemplateSpec {
    template: Template::Script,
    subject: Subject::Word,
    deck: Deck::Words,
    entry: Entry::ReadStability(7.0),
    retention: 0.9,
    new_per_day: 20,
    graded_by: GradedBy::Learner,
    front: &[Face::Term, Face::Context],
    back: &[Face::Reading, Face::Meaning, Face::Notes, Face::Audio],
};
