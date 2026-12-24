//! How Han characters are built: the parts of one, which strokes draw each, why
//! it holds them, and the parts it could be mistaken to hold. A character that
//! is one shape, or whose parts are not all known, has no build.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const DATA: &str = include_str!("../data/parts.tsv");

/// One character that has parts.
#[derive(Debug, Clone, Copy)]
pub struct Build {
    pub character: char,
    /// The Ideographic Description Sequence: `⿰女子`.
    pub layout: &'static str,
    /// Per stroke, the index of its part, as digits.
    strokes: &'static str,
    /// The part that gives the meaning, and the one that hints at the sound.
    pub semantic: Option<char>,
    pub phonetic: Option<char>,
    /// What the meaning part stands for when there is a sound part, else a
    /// sentence on the whole character.
    pub hint: Option<&'static str>,
}

/// One part, as a dictionary has it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Part {
    pub reading: Option<&'static str>,
    pub meaning: Option<&'static str>,
    /// The same part in the other script or another position, which would be
    /// unfair to count as wrong.
    twins: &'static str,
    /// How many characters hold it.
    uses: usize,
}

/// Parts most fonts draw alike.
const SAME_LOOK: [&str; 3] = ["囗口", "月⺼", "日曰"];

struct Tables {
    builds: Vec<Build>,
    /// Each build's layout, in the same order.
    layouts: Vec<Vec<char>>,
    at: HashMap<char, usize>,
    parts: HashMap<char, Part>,
}

fn is_operator(c: char) -> bool {
    ('⿰'..='⿻').contains(&c)
}

impl Build {
    pub fn parts(&self) -> Vec<char> {
        self.layout.chars().filter(|c| !is_operator(*c)).collect()
    }

    pub fn strokes(&self) -> Vec<u8> {
        self.strokes.bytes().map(|b| b - b'0').collect()
    }
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut builds: Vec<Build> = Vec::new();
        let mut parts: HashMap<char, Part> = HashMap::new();
        for line in DATA.lines() {
            let mut cells = line.split('\t');
            let mut cell = || cells.next().unwrap_or_default();
            let some = |text: &'static str| (!text.is_empty()).then_some(text);
            let Some(character) = cell().chars().next() else {
                continue;
            };
            let build = Build {
                character,
                layout: cell(),
                strokes: cell(),
                semantic: cell().chars().next(),
                phonetic: cell().chars().next(),
                hint: some(cell()),
            };
            let part = parts.entry(character).or_default();
            part.reading = some(cell());
            part.meaning = some(cell());
            part.twins = cell();
            if !build.layout.is_empty() {
                for held in build.parts().into_iter().collect::<HashSet<_>>() {
                    parts.entry(held).or_default().uses += 1;
                }
                builds.push(build);
            }
        }
        Tables {
            layouts: builds.iter().map(|b| b.layout.chars().collect()).collect(),
            at: builds
                .iter()
                .enumerate()
                .map(|(i, b)| (b.character, i))
                .collect(),
            builds,
            parts,
        }
    })
}

/// `None` for a character with nothing to put together.
pub fn build(character: char) -> Option<&'static Build> {
    let tables = tables();
    tables.at.get(&character).map(|i| &tables.builds[*i])
}

pub fn part(part: char) -> Part {
    tables().parts.get(&part).copied().unwrap_or_default()
}

/// Up to `count` parts `build` does not hold, most tempting first: those that
/// make another character in the place of one of its own, commonest first and
/// each place in turn, then those common in such a place, then any.
pub fn lookalikes(build: &Build, count: usize) -> Vec<char> {
    let tables = tables();
    let layout: Vec<char> = build.layout.chars().collect();
    let own = build.parts();
    let taken: HashSet<char> = own
        .iter()
        .flat_map(|c| {
            let alike = SAME_LOOK.iter().filter(|same| same.contains(*c));
            let alike = alike.flat_map(|same| same.chars());
            part(*c).twins.chars().chain(alike).chain([*c])
        })
        .collect();
    let slots: Vec<usize> = (0..layout.len())
        .filter(|i| !is_operator(layout[*i]))
        .collect();
    let mut swaps = vec![HashSet::new(); slots.len()];
    let mut common = vec![HashSet::new(); slots.len()];
    for chars in &tables.layouts {
        if chars.len() != layout.len() || chars[0] != layout[0] {
            continue;
        }
        let differing = (0..chars.len()).filter(|i| chars[*i] != layout[*i]).count();
        for (nth, i) in slots.iter().enumerate() {
            if chars[*i] == layout[*i] || is_operator(chars[*i]) || taken.contains(&chars[*i]) {
                continue;
            }
            common[nth].insert(chars[*i]);
            if differing == 1 {
                swaps[nth].insert(chars[*i]);
            }
        }
    }
    let mut out: Vec<char> = Vec::new();
    let any = tables.parts.keys().filter(|c| !taken.contains(c));
    for pool in [swaps, common, vec![any.copied().collect()]] {
        let ranked: Vec<Vec<char>> = pool
            .into_iter()
            .map(|set| {
                let mut ranked: Vec<char> = set.into_iter().collect();
                ranked.sort_by_key(|c| (Reverse(part(*c).uses), *c));
                ranked
            })
            .collect();
        let longest = ranked.iter().map(Vec::len).max().unwrap_or(0);
        for candidate in (0..longest).flat_map(|n| ranked.iter().filter_map(move |r| r.get(n))) {
            if out.len() >= count {
                return out;
            }
            if !out.contains(candidate) {
                out.push(*candidate);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_has_parts_in_order_and_every_stroke_has_one() {
        let hao = build('好').unwrap();
        assert_eq!(hao.parts(), ['女', '子']);
        assert_eq!(hao.strokes(), [0, 0, 0, 1, 1, 1]);
        for b in &tables().builds {
            let parts = b.parts();
            assert!((2..=4).contains(&parts.len()), "{}", b.character);
            for i in 0..parts.len() {
                assert!(b.strokes().contains(&(i as u8)), "{}", b.character);
            }
            assert!(b.strokes().iter().all(|s| usize::from(*s) < parts.len()));
        }
        assert!(tables().builds.len() > 9000);
    }

    #[test]
    fn a_simple_shape_has_no_build() {
        for c in ['人', '不', '书', '一', 'a'] {
            assert!(build(c).is_none(), "{c}");
        }
    }

    #[test]
    fn the_sound_and_meaning_parts_are_told_apart() {
        let qing = build('请').unwrap();
        assert_eq!((qing.semantic, qing.phonetic), (Some('讠'), Some('青')));
        assert_eq!(part('青').reading, Some("qīng"));
    }

    #[test]
    fn lookalikes_make_other_characters_and_never_a_right_answer() {
        let qing = build('请').unwrap();
        let tiles = lookalikes(qing, 8);
        assert_eq!(tiles.len(), 8);
        assert!(tiles.contains(&'氵'), "清: {tiles:?}");
        for own in ['讠', '青', '言'] {
            assert!(!tiles.contains(&own), "{own}: {tiles:?}");
        }
        assert!(!lookalikes(build('国').unwrap(), 8).contains(&'口'));
        let few_share_its_shape = build('事').unwrap();
        for b in tables()
            .builds
            .iter()
            .step_by(97)
            .chain([few_share_its_shape])
        {
            let tiles = lookalikes(b, 7);
            assert_eq!(tiles.len(), 7, "{}: {tiles:?}", b.character);
            assert!(tiles.iter().all(|t| !b.parts().contains(t)));
        }
    }
}
