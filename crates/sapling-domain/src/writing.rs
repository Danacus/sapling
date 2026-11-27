//! What a character-writing fact may name: one Han character, at one of the
//! ladder's levels. The ladder itself — what a level shows, how an outcome
//! grades and moves it — is the `write` template's (`cards/write.rs`).

/// Levels run `0..WRITING_LEVELS`: demo, trace, recall with hints, recall.
pub const WRITING_LEVELS: u8 = 4;

/// Whether `c` is a Han ideograph, by Unicode block: the unified ideographs,
/// their extensions A through I, and the compatibility ideographs.
pub fn is_han(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2FA1F
            | 0x30000..=0x323AF
    )
}

/// The one Han character `text` is, or `None` for anything else.
pub fn single_han(text: &str) -> Option<char> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if is_han(c) => Some(c),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn han_is_one_ideograph() {
        assert_eq!(single_han("学"), Some('学'));
        assert_eq!(single_han("學"), Some('學'));
        assert_eq!(single_han("𠀋"), Some('𠀋'));
        assert_eq!(single_han("学生"), None);
        assert_eq!(single_han("a"), None);
        assert_eq!(single_han("あ"), None);
        assert_eq!(single_han("。"), None);
        assert_eq!(single_han(""), None);
    }
}
