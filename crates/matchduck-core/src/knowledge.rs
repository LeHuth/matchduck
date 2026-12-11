//! What the assistant and the users learned about the data, kept in `knowledge.json`: the
//! assistant starts every session without memory and reads these notes in its briefing.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::fill::DecidedBy;

const MAX_TOPIC: usize = 60;
const MAX_TEXT: usize = 1000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeEntry {
    pub id: u32,
    /// What it is about, such as `SHARC`, `open air`, or a customer's name.
    pub topic: String,
    pub text: String,
    #[serde(default)]
    pub by: DecidedBy,
    /// UTC, minutes.
    pub at: String,
}

/// The content of `knowledge.json`, oldest entry first.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KnowledgeStore {
    pub entries: Vec<KnowledgeEntry>,
    next_id: u32,
}

impl KnowledgeStore {
    /// Adds a note; topic and text become one line each.
    pub fn add(&mut self, topic: &str, text: &str, by: DecidedBy) -> Result<KnowledgeEntry> {
        let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (topic, text) = (one_line(topic), one_line(text));
        if topic.is_empty() || text.is_empty() {
            return Err(Error::Match(
                "Give the note a topic, such as SHARC or a customer's name, and a text.".to_owned(),
            ));
        }
        for (what, value, most) in [("topic", &topic, MAX_TOPIC), ("text", &text, MAX_TEXT)] {
            if value.chars().count() > most {
                return Err(Error::Match(format!(
                    "The {what} has {} characters; keep it to {most}.",
                    value.chars().count()
                )));
            }
        }
        if let Some(same) = self.entries.iter().find(|entry| entry.text.eq_ignore_ascii_case(&text)) {
            return Err(Error::Match(format!(
                "Note {} says the same already. Add only what is new.",
                same.id
            )));
        }
        let id = self.next_id.max(self.entries.iter().map(|entry| entry.id).max().unwrap_or(0)) + 1;
        self.next_id = id;
        let entry = KnowledgeEntry {
            id,
            topic,
            text,
            by,
            at: chrono::Utc::now().format("%Y-%m-%d %H:%M").to_string(),
        };
        self.entries.push(entry.clone());
        Ok(entry)
    }

    pub fn remove(&mut self, id: u32) {
        self.entries.retain(|entry| entry.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_get_ids_that_are_never_reused_and_need_a_topic_and_a_new_text() {
        let mut store = KnowledgeStore::default();

        let first = store.add(" SHARC ", "Merged cinemas\n keep one entry.", DecidedBy::Assistant).unwrap();
        store.remove(first.id);
        let second = store.add("TOBIS", "Zone 4 is Hamburg.", DecidedBy::Person).unwrap();
        let errors = [("", "Text"), ("TOBIS", "zone 4 is hamburg."), ("x", &"y".repeat(1001))]
            .map(|(topic, text)| store.add(topic, text, DecidedBy::Person).unwrap_err().to_string());

        assert_eq!((first.id, first.topic.as_str(), first.text.as_str()), (1, "SHARC", "Merged cinemas keep one entry."));
        assert_eq!((second.id, store.entries.len()), (2, 1));
        assert_eq!(
            errors,
            [
                "Give the note a topic, such as SHARC or a customer's name, and a text.",
                "Note 2 says the same already. Add only what is new.",
                "The text has 1001 characters; keep it to 1000.",
            ]
        );
    }
}
