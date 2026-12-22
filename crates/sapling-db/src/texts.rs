//! Reading texts, word marks and lookups.

use crate::core::Core;
use crate::schema::READABLE_TEXTS;
use crate::sql::{texts, Error, Param, Result, Row};
use sapling_domain::events::{
    Payload, TextAdded, TextDeleted, TextMediaSet, WordLookedUp, WordMarked,
};
use sapling_domain::objects::{TextContent, MAX_OBJECT_BYTES};
use sapling_domain::types::{valid_media, ReadingMedia, ReadingText, Segment, TextSource};

fn text_from(row: &Row) -> Result<ReadingText> {
    Ok(ReadingText {
        id: row.text("id")?.to_owned(),
        title: row.text("title")?.to_owned(),
        source: row.named("source", TextSource::from_name)?,
        topic: row.opt_text("topic")?.map(str::to_owned),
        segments: row.json("segments")?,
        media: row.opt_json("media")?.unwrap_or_default(),
        created_at: row.f64("createdAt")?,
    })
}

fn checked(media: &[ReadingMedia]) -> Result<()> {
    if valid_media(media) {
        return Ok(());
    }
    Err(Error(
        "A text holds one YouTube link and one file at most.".into(),
    ))
}

impl Core {
    /// Its body as an object and a `textAdded` naming it, in one transaction.
    pub fn add_text(&self, text: &ReadingText) -> Result<()> {
        checked(&text.media)?;
        let segments = text.segments.clone();
        let object = TextContent { segments }.to_object();
        if object.bytes.len() > MAX_OBJECT_BYTES {
            return Err(Error(
                "This text is too long to keep: its body is over 1 MiB.".into(),
            ));
        }
        let added = TextAdded::by_reference(text, object.hash.clone());
        let mut facts = vec![Payload::TextAdded(added)];
        // A `textAdded` names one recording; a second needs the set beside it.
        if text.media.len() > 1 {
            facts.push(Payload::TextMediaSet(TextMediaSet {
                text_id: text.id.clone(),
                media: text.media.clone(),
            }));
        }
        self.commit_with(facts, || self.store_object(&object).map(|_| ()))
    }

    pub fn add_generated_text(
        &self,
        title: String,
        segments: Vec<Segment>,
        topic: Option<String>,
    ) -> Result<String> {
        let id = self.new_id();
        self.add_text(&ReadingText {
            id: id.clone(),
            title,
            source: TextSource::Generated,
            topic,
            segments,
            media: Vec::new(),
            created_at: self.now(),
        })?;
        Ok(id)
    }

    pub fn set_text_media(&self, id: &str, media: &[ReadingMedia]) -> Result<()> {
        checked(media)?;
        self.commit(Payload::TextMediaSet(TextMediaSet {
            text_id: id.to_owned(),
            media: media.to_vec(),
        }))
    }

    pub fn get_texts(&self) -> Result<Vec<ReadingText>> {
        self.readable_texts("ORDER BY createdAt DESC", &[])
    }

    pub fn get_text(&self, id: &str) -> Result<Option<ReadingText>> {
        Ok(self
            .readable_texts("WHERE id = ?", &[Param::text(id)])?
            .pop())
    }

    /// A body that will not parse is skipped like an absent one, so one bad
    /// object cannot fail the whole library.
    fn readable_texts(&self, tail: &str, params: &[Param]) -> Result<Vec<ReadingText>> {
        Ok(self
            .query(&format!("SELECT * FROM {READABLE_TEXTS} {tail}"), params)?
            .iter()
            .filter_map(|row| text_from(row).ok())
            .collect())
    }

    pub fn delete_text(&self, id: &str) -> Result<()> {
        self.commit(Payload::TextDeleted(TextDeleted {
            text_id: id.to_owned(),
        }))
    }

    pub fn mark_word(&self, term: &str, known: bool) -> Result<()> {
        let term = term.trim();
        if term.is_empty() {
            return Ok(());
        }
        self.commit(Payload::WordMarked(WordMarked {
            term: term.to_owned(),
            known,
        }))
    }

    pub fn get_known_terms(&self) -> Result<Vec<String>> {
        texts(
            &self.query("SELECT term FROM wordMarks WHERE known = 1", &[])?,
            "term",
        )
    }

    pub fn record_lookup(&self, term: &str, text_id: &str, item_id: Option<&str>) -> Result<()> {
        let term = term.trim();
        if term.is_empty() {
            return Ok(());
        }
        self.commit(Payload::WordLookedUp(WordLookedUp {
            term: term.to_owned(),
            item_id: item_id.map(str::to_owned),
            text_id: text_id.to_owned(),
        }))
    }
}
