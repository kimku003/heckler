use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

use crate::{error::AppError, messages::Category};

const STORE_FILE: &str = "settings.json";
const STORE_KEY: &str = "settings";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub min_minutes: u32,
    pub max_minutes: u32,
    pub categories: Vec<Category>,
    pub max_intensity: u8,
    pub language: String,
    pub quiet_hours: QuietHours,
    pub paused: bool,
    pub snooze_until: Option<String>,
    pub autostart: bool,
    pub show_welcome: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            min_minutes: 20,
            max_minutes: 90,
            categories: all_categories(),
            max_intensity: 2,
            language: "en".to_owned(),
            quiet_hours: QuietHours::default(),
            paused: false,
            snooze_until: None,
            autostart: false,
            show_welcome: true,
        }
    }
}

impl Settings {
    pub fn validate(&mut self) {
        self.min_minutes = self.min_minutes.max(1);
        self.max_minutes = self.max_minutes.max(self.min_minutes);
        self.max_intensity = self.max_intensity.clamp(1, 3);

        if self.categories.is_empty() {
            self.categories = all_categories();
        }
        if self.language != "en" {
            self.language = "en".to_owned();
        }
        if self
            .snooze_until
            .as_deref()
            .is_some_and(|value| chrono::DateTime::parse_from_rfc3339(value).is_err())
        {
            self.snooze_until = None;
        }
        self.quiet_hours.validate();
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QuietHours {
    pub enabled: bool,
    pub start: String,
    pub end: String,
}

impl Default for QuietHours {
    fn default() -> Self {
        Self {
            enabled: true,
            start: "22:00".to_owned(),
            end: "08:00".to_owned(),
        }
    }
}

impl QuietHours {
    fn validate(&mut self) {
        if chrono::NaiveTime::parse_from_str(&self.start, "%H:%M").is_err() {
            self.start = "22:00".to_owned();
        }
        if chrono::NaiveTime::parse_from_str(&self.end, "%H:%M").is_err() {
            self.end = "08:00".to_owned();
        }
    }
}

pub fn load(app: &AppHandle) -> Result<Settings, AppError> {
    let store = app.store(STORE_FILE)?;
    let Some(value) = store.get(STORE_KEY) else {
        let settings = Settings::default();
        save(app, &settings)?;
        return Ok(settings);
    };

    match serde_json::from_value::<Settings>(value) {
        Ok(mut settings) => {
            settings.validate();
            Ok(settings)
        }
        Err(error) => {
            log::error!("failed to deserialize stored settings; using defaults: {error}");
            let settings = Settings::default();
            save(app, &settings)?;
            Ok(settings)
        }
    }
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), AppError> {
    let store = app.store(STORE_FILE)?;
    let mut validated = settings.clone();
    validated.validate();
    store.set(STORE_KEY, serde_json::to_value(validated)?);
    store.save()?;
    Ok(())
}

fn all_categories() -> Vec<Category> {
    vec![
        Category::Dev,
        Category::Finance,
        Category::Motivation,
        Category::Wellness,
    ]
}

#[cfg(test)]
mod tests {
    use super::{QuietHours, Settings, all_categories};

    #[test]
    fn defaults_match_the_product_requirements() {
        let settings = Settings::default();

        assert_eq!(settings.min_minutes, 20);
        assert_eq!(settings.max_minutes, 90);
        assert_eq!(settings.categories, all_categories());
        assert_eq!(settings.max_intensity, 2);
        assert_eq!(settings.language, "en");
        assert_eq!(settings.quiet_hours, QuietHours::default());
        assert!(!settings.paused);
        assert_eq!(settings.snooze_until, None);
        assert!(!settings.autostart);
        assert!(settings.show_welcome);
    }

    #[test]
    fn validation_clamps_ranges_and_restores_required_content_defaults() {
        let mut settings = Settings {
            min_minutes: 0,
            max_minutes: 0,
            categories: Vec::new(),
            max_intensity: u8::MAX,
            language: "fr".to_owned(),
            quiet_hours: QuietHours {
                enabled: true,
                start: "25:61".to_owned(),
                end: "invalid".to_owned(),
            },
            snooze_until: Some("not a timestamp".to_owned()),
            ..Settings::default()
        };

        settings.validate();

        assert_eq!(settings.min_minutes, 1);
        assert_eq!(settings.max_minutes, 1);
        assert_eq!(settings.categories, all_categories());
        assert_eq!(settings.max_intensity, 3);
        assert_eq!(settings.language, "en");
        assert_eq!(settings.snooze_until, None);
        assert_eq!(settings.quiet_hours.start, "22:00");
        assert_eq!(settings.quiet_hours.end, "08:00");
    }

    #[test]
    fn validation_raises_maximum_to_minimum() {
        let mut settings = Settings {
            min_minutes: 40,
            max_minutes: 10,
            ..Settings::default()
        };

        settings.validate();

        assert_eq!(settings.max_minutes, 40);
    }

    #[test]
    fn settings_json_uses_camel_case_and_round_trips() {
        let settings = Settings::default();
        let json = serde_json::to_value(&settings).expect("settings serialize");

        assert_eq!(json["minMinutes"], 20);
        assert_eq!(json["maxMinutes"], 90);
        assert_eq!(json["maxIntensity"], 2);
        assert_eq!(json["quietHours"]["start"], "22:00");
        assert_eq!(
            serde_json::from_value::<Settings>(json).expect("settings deserialize"),
            settings
        );
    }

    #[test]
    fn missing_fields_use_defaults_and_unknown_fields_are_ignored() {
        let settings: Settings = serde_json::from_str(r#"{"minMinutes":5,"futureOption":true}"#)
            .expect("partial settings deserialize");

        assert_eq!(settings.min_minutes, 5);
        assert_eq!(settings.max_minutes, 90);
        assert_eq!(settings.categories, all_categories());
    }
}
