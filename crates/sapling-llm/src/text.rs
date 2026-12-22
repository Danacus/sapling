//! The string rules prompts and replies need.

use sapling_challenges::text::fold_diacritics;
pub use sapling_challenges::vocabulary::{reading_key, same_card, term_key};

/// `{name}` placeholders in a prompt, filled.
pub fn template(text: &str, vars: &[(&str, &str)]) -> String {
    let mut out = text.trim_end().to_owned();
    for (name, with) in vars {
        out = out.replace(&format!("{{{name}}}"), with);
    }
    out
}

/// How forgiving to be about a typed romanization: case, tone marks,
/// apostrophes, hyphens and all spacing ignored.
pub fn same_romanization(a: &str, b: &str) -> bool {
    let loose = |text: &str| -> String {
        fold_diacritics(&text.to_lowercase())
            .chars()
            .filter(|c| !c.is_whitespace() && !"'’ʼ-".contains(*c))
            .collect()
    };
    loose(a) == loose(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_romanization_is_the_same_whatever_its_spacing_case_and_tones() {
        assert!(same_romanization("ni hao ma", "Nǐ hǎo ma"));
        assert!(same_romanization("kafei", "kā fēi"));
        assert!(same_romanization("xi'an", "Xī’ān"));
        assert!(!same_romanization("ni hao", "ni men hao"));
    }
}
