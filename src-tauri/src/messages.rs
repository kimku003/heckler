use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
};

use rand::{Rng, RngExt, seq::IndexedRandom};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, path::BaseDirectory};

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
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

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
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

pub fn load_custom(app: &AppHandle) -> Vec<Message> {
    match read_custom(app) {
        Ok(messages) => messages,
        Err(error) => {
            log::error!("failed to load custom messages: {error}");
            Vec::new()
        }
    }
}

pub fn read_custom(app: &AppHandle) -> Result<Vec<Message>, crate::error::AppError> {
    let path = custom_messages_path(app)?;
    let contents = match std::fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let entries: Vec<serde_json::Value> = serde_json::from_str(&contents)?;
    let mut ids = HashSet::new();
    let mut messages = Vec::new();

    for (index, entry) in entries.into_iter().enumerate() {
        let message: Message = match serde_json::from_value(entry) {
            Ok(message) => message,
            Err(error) => {
                log::warn!("skipping invalid custom message at index {index}: {error}");
                continue;
            }
        };
        if let Err(error) = validate_custom_message(&message) {
            log::warn!("skipping invalid custom message at index {index}: {error}");
            continue;
        }
        if !ids.insert(message.id.clone()) {
            log::warn!(
                "skipping duplicate custom message id at index {index}: {}",
                message.id
            );
            continue;
        }
        messages.push(message);
    }

    Ok(messages)
}

pub fn save_custom(app: &AppHandle, messages: &[Message]) -> Result<(), crate::error::AppError> {
    let mut ids = HashSet::new();
    for message in messages {
        validate_custom_message(message).map_err(crate::error::AppError::InvalidCustomMessage)?;
        if !ids.insert(message.id.as_str()) {
            return Err(crate::error::AppError::InvalidCustomMessage(format!(
                "duplicate id {}",
                message.id
            )));
        }
    }

    let path = custom_messages_path(app)?;
    let contents = serde_json::to_string_pretty(messages)?;
    std::fs::write(path, contents)?;
    Ok(())
}

pub fn generate_custom_id() -> String {
    let mut bytes = rand::rng().random::<[u8; 16]>();
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "custom-{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

pub fn validate_custom_message(message: &Message) -> Result<(), String> {
    if !is_custom_id(&message.id) {
        return Err("id must be a custom UUID".to_owned());
    }
    if message.text.trim().is_empty() {
        return Err("text cannot be empty".to_owned());
    }
    if message.text.chars().count() > 140 {
        return Err("text cannot exceed 140 characters".to_owned());
    }
    if !(1..=3).contains(&message.intensity) {
        return Err("intensity must be between 1 and 3".to_owned());
    }
    if message.lang != "en" {
        return Err("language must be en".to_owned());
    }
    Ok(())
}

fn is_custom_id(id: &str) -> bool {
    let Some(uuid) = id.strip_prefix("custom-") else {
        return false;
    };
    let bytes = uuid.as_bytes();
    bytes.len() == 36
        && [8, 13, 18, 23]
            .into_iter()
            .all(|index| bytes[index] == b'-')
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| [8, 13, 18, 23].contains(&index) || byte.is_ascii_hexdigit())
        && bytes[14] == b'4'
        && matches!(bytes[19].to_ascii_lowercase(), b'8' | b'9' | b'a' | b'b')
}

pub fn merge_custom(builtin: &[Message], custom: &[Message]) -> Vec<Message> {
    let mut ids: HashSet<_> = builtin.iter().map(|message| message.id.as_str()).collect();
    let mut merged = builtin.to_vec();

    for message in custom {
        if let Err(error) = validate_custom_message(message) {
            log::warn!("skipping invalid custom message {}: {error}", message.id);
            continue;
        }
        if !ids.insert(message.id.as_str()) {
            log::warn!("skipping duplicate custom message id: {}", message.id);
            continue;
        }
        merged.push(message.clone());
    }

    merged
}

fn custom_messages_path(app: &AppHandle) -> Result<PathBuf, crate::error::AppError> {
    let app_data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&app_data_dir)?;
    Ok(app_data_dir.join("custom_messages.json"))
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

pub fn pick<'a, R>(
    bank: &'a [Message],
    categories: &[Category],
    max_intensity: u8,
    language: &str,
    recent: &VecDeque<String>,
    rng: &mut R,
) -> Option<&'a Message>
where
    R: Rng + ?Sized,
{
    let recent_limit = (bank.len() / 2).min(20);
    let recent_ids: HashSet<_> = recent
        .iter()
        .rev()
        .take(recent_limit)
        .map(String::as_str)
        .collect();

    let candidates: Vec<_> = bank
        .iter()
        .filter(|message| {
            categories.contains(&message.category)
                && message.intensity <= max_intensity
                && message.lang == language
                && !recent_ids.contains(message.id.as_str())
        })
        .collect();

    candidates.choose(rng).copied()
}

#[cfg(test)]
mod tests {
    use std::collections::{HashSet, VecDeque};

    use super::{
        Category, Message, generate_custom_id, merge_custom, parse_messages,
        validate_custom_message,
    };
    use rand::{SeedableRng, rngs::StdRng};

    const BUILTIN_MESSAGES: &str = include_str!("../resources/messages.json");

    #[test]
    fn builtin_bank_has_valid_unique_messages() {
        let messages = parse_messages(BUILTIN_MESSAGES);
        let ids: HashSet<_> = messages.iter().map(|message| &message.id).collect();
        let categories: HashSet<_> = messages
            .iter()
            .map(|message| message.category.clone())
            .collect();

        assert!(messages.len() >= 150);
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
        let category_counts = [
            Category::Dev,
            Category::Finance,
            Category::Motivation,
            Category::Wellness,
        ]
        .map(|category| {
            messages
                .iter()
                .filter(|message| message.category == category)
                .count()
        });
        assert!(
            category_counts
                .into_iter()
                .all(|count| count * 4 >= messages.len())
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

    #[test]
    fn picker_filters_by_category_intensity_and_language() {
        let bank = parse_messages(BUILTIN_MESSAGES);
        let categories = [Category::Dev];
        let recent = VecDeque::new();
        let mut rng = StdRng::seed_from_u64(42);

        for _ in 0..20 {
            let message = super::pick(&bank, &categories, 1, "en", &recent, &mut rng)
                .expect("matching messages exist");

            assert_eq!(message.category, Category::Dev);
            assert!(message.intensity <= 1);
            assert_eq!(message.lang, "en");
        }
    }

    #[test]
    fn picker_excludes_recent_messages_up_to_half_the_bank() {
        let bank = parse_messages(
            r#"[
                {"id":"dev-001","text":"One.","category":"dev","intensity":1,"lang":"en"},
                {"id":"dev-002","text":"Two.","category":"dev","intensity":1,"lang":"en"},
                {"id":"dev-003","text":"Three.","category":"dev","intensity":1,"lang":"en"},
                {"id":"dev-004","text":"Four.","category":"dev","intensity":1,"lang":"en"}
            ]"#,
        );
        let categories = [Category::Dev];
        let recent = VecDeque::from([
            String::from("dev-001"),
            String::from("dev-002"),
            String::from("dev-003"),
        ]);
        let mut rng = StdRng::seed_from_u64(7);

        let message = super::pick(&bank, &categories, 1, "en", &recent, &mut rng)
            .expect("non-recent messages exist");

        assert!(["dev-001", "dev-004"].contains(&message.id.as_str()));
    }

    #[test]
    fn picker_returns_none_when_no_message_matches() {
        let bank = parse_messages(BUILTIN_MESSAGES);
        let recent = VecDeque::new();
        let mut rng = StdRng::seed_from_u64(11);

        assert!(super::pick(&bank, &[], 3, "en", &recent, &mut rng).is_none());
    }

    fn custom_message(text: &str) -> Message {
        Message {
            id: generate_custom_id(),
            text: text.to_owned(),
            category: Category::Dev,
            intensity: 2,
            lang: "en".to_owned(),
        }
    }

    #[test]
    fn custom_id_generator_produces_valid_custom_uuids() {
        let message = custom_message("Roast my code.");

        assert_eq!(message.id.len(), "custom-".len() + 36);
        assert!(validate_custom_message(&message).is_ok());
    }

    #[test]
    fn custom_message_validation_rejects_invalid_content() {
        let mut message = custom_message(" ");
        assert!(validate_custom_message(&message).is_err());

        message.text = "x".repeat(141);
        assert!(validate_custom_message(&message).is_err());

        message.text = "Valid again.".to_owned();
        message.intensity = 4;
        assert!(validate_custom_message(&message).is_err());

        message.intensity = 2;
        message.lang = "fr".to_owned();
        assert!(validate_custom_message(&message).is_err());
    }

    #[test]
    fn merge_custom_adds_valid_messages_without_duplicate_ids() {
        let custom = custom_message("Roast my code.");
        let duplicate = custom.clone();
        let invalid = Message {
            id: "custom-invalid".to_owned(),
            ..custom_message("Invalid ID.")
        };
        let builtin = parse_messages(
            r#"[{"id":"dev-001","text":"Built in.","category":"dev","intensity":1,"lang":"en"}]"#,
        );

        let merged = merge_custom(&builtin, &[custom.clone(), duplicate, invalid]);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[1], custom);
    }
}
