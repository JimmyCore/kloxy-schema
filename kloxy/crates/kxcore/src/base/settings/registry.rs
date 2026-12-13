//! Choice definitions shared by the settings window, file reader and command parser.

use serde::Serialize;

#[derive(Serialize)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
}

const fn choice(value: &'static str, label: &'static str) -> Choice {
    Choice { value, label }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    User,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    View,
}

#[derive(Serialize)]
pub struct ChoiceSetting {
    pub label: &'static str,
    pub help: &'static str,
    pub synonyms: &'static [&'static str],
    pub default: &'static str,
    pub options: &'static [Choice],
    pub scope: Scope,
    pub lockable: bool,
    pub effect: Effect,
}

impl ChoiceSetting {
    const fn user_view(label: &'static str, help: &'static str, synonyms: &'static [&'static str], options: &'static [Choice]) -> Self {
        Self { label, help, synonyms, default: options[0].value, options, scope: Scope::User, lockable: false, effect: Effect::View }
    }

    fn accepts(&self, value: &str) -> bool {
        self.options.iter().any(|option| option.value == value)
    }

    pub(super) fn sanitize(&self, value: &mut String) {
        if !self.accepts(value) {
            self.default.clone_into(value);
        }
    }

    pub(super) fn parse(&self, input: &str) -> Result<String, String> {
        let value = input.to_lowercase();
        if self.accepts(&value) {
            return Ok(value);
        }
        let allowed = self.options.iter().map(|option| option.value).collect::<Vec<_>>().join(", ");
        Err(format!("{} „{input}“: {allowed}.", self.label))
    }
}

#[derive(Serialize)]
pub struct ChoiceRegistry {
    #[serde(rename = "ui.scroll")]
    pub scroll: ChoiceSetting,
    #[serde(rename = "sheet.grid_style")]
    pub grid_style: ChoiceSetting,
    #[serde(rename = "sheet.crosshair")]
    pub crosshair: ChoiceSetting,
}

pub const SCROLL_MODES: [&str; 2] = ["fliessend", "seite"];
// The old settings file stores the grid style by its index.
pub const GRID_STYLES: [&str; 3] = ["punkte", "kreuze", "linien"];
pub const CROSSHAIRS: [&str; 3] = ["klein", "ganz", "aus"];

pub static CHOICES: ChoiceRegistry = ChoiceRegistry {
    scroll: ChoiceSetting::user_view(
        "Scrollen",
        "Mit dem Mausrad fliessend scrollen oder blattweise wechseln",
        &["Mausrad", "Blattwechsel", "scroll"],
        &[choice(SCROLL_MODES[0], "Fliessend"), choice(SCROLL_MODES[1], "Seite")],
    ),
    grid_style: ChoiceSetting::user_view(
        "Rasterdarstellung",
        "Form der Rastermarken auf dem Blatt",
        &["Rasterform", "Rasterstil", "grid style"],
        &[choice(GRID_STYLES[0], "Punkte"), choice(GRID_STYLES[1], "Kreuze"), choice(GRID_STYLES[2], "Linien")],
    ),
    crosshair: ChoiceSetting::user_view(
        "Fadenkreuz",
        "Grösse des Fadenkreuzes in den Zeichenwerkzeugen",
        &["Zeiger", "crosshair"],
        &[choice(CROSSHAIRS[0], "Klein"), choice(CROSSHAIRS[1], "Ganz"), choice(CROSSHAIRS[2], "Aus")],
    ),
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{args_to_patch, Settings};

    #[test]
    fn offered_choices_round_trip_through_command_and_file() {
        let registry = serde_json::to_value(&CHOICES).unwrap();
        let defaults = serde_json::to_value(Settings::default()).unwrap();
        for (key, alias) in [("ui.scroll", "scroll"), ("sheet.grid_style", "rasterstil"), ("sheet.crosshair", "fadenkreuz")] {
            let (group, field) = key.split_once('.').unwrap();
            let definition = &registry[key];
            assert_eq!(defaults[group][field], definition["default"]);
            for option in definition["options"].as_array().unwrap() {
                let value = option["value"].as_str().unwrap();
                let patch = args_to_patch(&[(alias.into(), value.to_uppercase())]).unwrap();
                assert_eq!(patch[group][field], value);
                let mut settings: Settings = serde_json::from_value(patch).unwrap();
                settings.sanitize();
                assert_eq!(serde_json::to_value(settings).unwrap()[group][field], value);
            }
            let error = args_to_patch(&[(alias.into(), "unbekannt".into())]).unwrap_err();
            assert!(error.contains(definition["label"].as_str().unwrap()), "{error}");
            let mut invalid = defaults.clone();
            invalid[group][field] = "unbekannt".into();
            let mut settings: Settings = serde_json::from_value(invalid).unwrap();
            settings.sanitize();
            assert_eq!(serde_json::to_value(settings).unwrap()[group][field], definition["default"]);
        }
    }
}
