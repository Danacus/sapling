//! Prose: one segment per paragraph, kept verbatim, its own line breaks
//! included. Sentences are cut on screen, never in the store.

use crate::subtitles::normalize_newlines;

/// Whether a line is blank: nothing on it but spaces and tabs.
fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// Runs of lines separated by blank ones, each trimmed. A byte-order mark and
/// CRLF/CR endings are normalised first.
pub fn split_paragraphs(text: &str) -> Vec<String> {
    let normalized = normalize_newlines(text);
    let mut out = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    for line in normalized.split('\n') {
        if is_blank(line) {
            if !paragraph.is_empty() {
                out.push(paragraph.join("\n").trim().to_owned());
                paragraph.clear();
            }
        } else {
            paragraph.push(line);
        }
    }
    if !paragraph.is_empty() {
        out.push(paragraph.join("\n").trim().to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_on_blank_lines_and_keeps_each_paragraph_whole() {
        assert_eq!(
            split_paragraphs("Fuimos al restaurante. Pedí sopa.\n\nLa cuenta no era cara."),
            [
                "Fuimos al restaurante. Pedí sopa.",
                "La cuenta no era cara."
            ]
        );
    }

    #[test]
    fn keeps_the_line_breaks_inside_a_paragraph() {
        assert_eq!(
            split_paragraphs("床前明月光\n疑是地上霜\n\n举头望明月\n低头思故乡"),
            ["床前明月光\n疑是地上霜", "举头望明月\n低头思故乡"]
        );
    }

    #[test]
    fn treats_a_run_of_blank_or_whitespace_lines_as_one_break_and_trims() {
        assert_eq!(
            split_paragraphs("\u{FEFF}  Uno. \r\n \t \r\n\r\n\r\n  Dos.  \r\n"),
            ["Uno.", "Dos."]
        );
    }

    #[test]
    fn has_nothing_to_say_about_an_empty_text() {
        assert!(split_paragraphs("").is_empty());
        assert!(split_paragraphs("  \n \n").is_empty());
    }
}
