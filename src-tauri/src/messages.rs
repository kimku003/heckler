use std::collections::HashSet;

use serde::Deserialize;
use tauri::{AppHandle, Manager, path::BaseDirectory};

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Dev,
    Finance,
    Motivation,
    Wellness,
}

impl Category {
    fn id_prefix(&self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Finance => "fin",
            Self::Motivation => "mot",
            Self::Wellness => "well",
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Message {
    pub id: String,
    pub text: String,
    pub category: Category,
    pub intensity: u8,
    pub lang: String,
}

pub fn load_builtin(app: &AppHandle) -> Vec<Message> {
    let path = match app
        .path()
        .resolve("resources/messages.json", BaseDirectory::Resource)
    {
        Ok(path) => path,
        Err(error) => {
            log::error!("failed to resolve built-in message bank resource: {error}");
            return Vec::new();
        }
    };

    let contents = match std::fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(error) => {
            log::error!(
                "failed to read built-in message bank at {}: {error}",
                path.display()
            );
            return Vec::new();
        }
    };

    parse_messages(&contents)
}

fn parse_messages(contents: &str) -> Vec<Message> {
    let entries: Vec<serde_json::Value> = match serde_json::from_str(contents) {
        Ok(entries) => entries,
        Err(error) => {
            log::error!("failed to parse built-in message bank: {error}");
            return Vec::new();
        }
    };

    let mut ids = HashSet::new();
    let mut messages = Vec::new();

    for (index, entry) in entries.into_iter().enumerate() {
        let message: Message = match serde_json::from_value(entry) {
            Ok(message) => message,
            Err(error) => {
                log::warn!("skipping invalid built-in message at index {index}: {error}");
                continue;
            }
        };

        if !is_valid(&message) {
            log::warn!(
                "skipping invalid built-in message at index {index}: id={}, category={:?}",
                message.id,
                message.category
            );
            continue;
        }

        if !ids.insert(message.id.clone()) {
            log::warn!(
                "skipping duplicate built-in message id at index {index}: {}",
                message.id
            );
            continue;
        }

        messages.push(message);
    }

    messages
}

fn is_valid(message: &Message) -> bool {
    let (category, sequence) = match message.id.split_once('-') {
        Some(parts) => parts,
        None => return false,
    };

    category == message.category.id_prefix()
        && sequence.len() == 3
        && sequence.bytes().all(|byte| byte.is_ascii_digit())
        && !message.text.trim().is_empty()
        && message.text.chars().count() <= 140
        && (1..=3).contains(&message.intensity)
        && !message.lang.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Category, Message, parse_messages};

    const BUILTIN_MESSAGES: &str = include_str!("../resources/messages.json");

    #[test]
    fn builtin_bank_has_valid_unique_messages() {
        let messages = parse_messages(BUILTIN_MESSAGES);
        let ids: HashSet<_> = messages.iter().map(|message| &message.id).collect();
        let categories: HashSet<_> = messages
            .iter()
            .map(|message| message.category.clone())
            .collect();

        assert_eq!(messages.len(), 34);
        assert_eq!(ids.len(), messages.len());
        assert_eq!(
            categories,
            HashSet::from([
                Category::Dev,
                Category::Finance,
                Category::Motivation,
                Category::Wellness,
            ])
        );
        assert!(
            messages
                .iter()
                .all(|message| !message.text.is_empty() && message.text.chars().count() <= 140)
        );
    }

    #[test]
    fn parser_skips_invalid_entries_and_duplicate_ids() {
        let contents = r#"[
            {"id":"dev-001","text":"Valid message.","category":"dev","intensity":1,"lang":"en"},
            {"id":"dev-001","text":"Duplicate id.","category":"dev","intensity":1,"lang":"en"},
            {"id":"dev-002","text":"","category":"dev","intensity":1,"lang":"en"},
            {"id":"other-001","text":"Invalid category id.","category":"dev","intensity":1,"lang":"en"},
            {"id":"dev-003","text":"Invalid category.","category":"unknown","intensity":1,"lang":"en"},
            {"id":"dev-004","text":"{}","category":"dev","intensity":1,"lang":"en"}
        ]"#;

        let contents = contents.replacen("{}", &"x".repeat(141), 1);
        let messages = parse_messages(&contents);

        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].id, "dev-001");
    }

    #[test]
    fn message_schema_deserializes_expected_fields() {
        let message: Message = serde_json::from_str(
            r#"{"id":"well-001","text":"Drink water.","category":"wellness","intensity":1,"lang":"en"}"#,
        )
        .expect("valid message schema");

        assert_eq!(message.category, Category::Wellness);
    }
}
