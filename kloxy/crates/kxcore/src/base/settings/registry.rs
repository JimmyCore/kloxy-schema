//! Setting definitions shared by the settings window, file reader and command parser.

use kxmodel::placing::TerminalInsert;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Choice<T = &'static str> {
    pub value: T,
    pub label: &'static str,
}

const fn choice<T>(value: T, label: &'static str) -> Choice<T> {
    Choice { value, label }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    User,
    Company,
    Project,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    View,
    NewWork,
}

#[derive(Debug, Serialize)]
pub struct ChoiceSetting<T: 'static = &'static str> {
    pub label: &'static str,
    pub help: &'static str,
    pub synonyms: &'static [&'static str],
    pub default: T,
    pub options: &'static [Choice<T>],
    pub scopes: &'static [Scope],
    pub lockable: bool,
    pub effect: Effect,
}

impl ChoiceSetting {
    const fn user_view(label: &'static str, help: &'static str, synonyms: &'static [&'static str], options: &'static [Choice]) -> Self {
        Self { label, help, synonyms, default: options[0].value, options, scopes: &[Scope::User], lockable: false, effect: Effect::View }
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

#[derive(Debug, Serialize)]
pub struct ChoiceRegistry {
    #[serde(rename = "ui.scroll")]
    pub scroll: ChoiceSetting,
    #[serde(rename = "sheet.grid_style")]
    pub grid_style: ChoiceSetting,
    #[serde(rename = "sheet.crosshair")]
    pub crosshair: ChoiceSetting,
    #[serde(rename = "numbering.terminal_insert")]
    pub terminal_insert: ChoiceSetting<TerminalInsert>,
}

pub const SCROLL_MODES: [&str; 2] = ["fliessend", "seite"];
// The old settings file stores the grid style by its index.
pub const GRID_STYLES: [&str; 3] = ["punkte", "kreuze", "linien"];
pub const CROSSHAIRS: [&str; 3] = ["klein", "ganz", "aus"];

pub static CHOICES: ChoiceRegistry = ChoiceRegistry {
    terminal_insert: ChoiceSetting {
        label: "Eingefügte Klemme",
        help: "Nummer einer neuen Klemme zwischen zwei Klemmen derselben Leiste",
        synonyms: &["Klemmennummer", "Zwischennummer", "terminal numbering"],
        default: TerminalInsert::Next,
        options: &[choice(TerminalInsert::Next, TerminalInsert::Next.choice().1), choice(TerminalInsert::Between, TerminalInsert::Between.choice().1)],
        scopes: &[Scope::Company, Scope::Project],
        lockable: true,
        effect: Effect::NewWork,
    },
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

/// A numeric preference may have a named automatic value outside its custom range.
#[derive(Debug, Serialize)]
pub struct NumberSetting {
    pub label: &'static str,
    pub help: &'static str,
    pub synonyms: &'static [&'static str],
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub unit: &'static str,
    pub presets: &'static [f64],
    pub automatic: Option<Choice<f64>>,
    pub scopes: &'static [Scope],
    pub lockable: bool,
    pub effect: Effect,
}

impl NumberSetting {
    pub(super) fn parse(&self, input: &str) -> Result<f64, String> {
        let value: f64 = input.replace(',', ".").parse().map_err(|_| format!("{} „{input}“ ist keine Zahl.", self.label))?;
        if (self.min..=self.max).contains(&value) || self.automatic.as_ref().is_some_and(|a| value == a.value) {
            return Ok(value);
        }
        let automatic = self.automatic.as_ref().map(|a| format!("{} ({}) oder ", a.value, a.label)).unwrap_or_default();
        Err(format!("{}: {automatic}{} bis {} {}.", self.label, self.min.to_string().replace('.', ","), self.max, self.unit))
    }

    pub(super) fn sanitize(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return self.default;
        }
        if let Some(automatic) = &self.automatic {
            if value < self.min {
                return automatic.value;
            }
        }
        value.clamp(self.min, self.max)
    }
}

#[derive(Debug, Serialize)]
pub struct NumberRegistry {
    #[serde(rename = "sheet.grid")]
    pub grid: NumberSetting,
    #[serde(rename = "sheet.snap_radius_px")]
    pub snap_radius: NumberSetting,
}

pub const NUMBERS: NumberRegistry = NumberRegistry {
    grid: NumberSetting {
        label: "Rasterweite",
        help: "Abstand zwischen zwei Rasterpunkten auf dem Blatt",
        synonyms: &["Rasterabstand", "grid spacing"],
        default: 0.0,
        min: 0.5,
        max: 500.0,
        unit: "pt",
        presets: &[2.5, 5.0, 10.0, 12.5, 20.0, 25.0, 50.0, 100.0],
        automatic: Some(choice(0.0, "Wie das Blatt")),
        scopes: &[Scope::User],
        lockable: false,
        effect: Effect::View,
    },
    snap_radius: NumberSetting {
        label: "Fangradius",
        help: "Abstand zum Zeiger, in dem Anschlüsse und Leitungen gefangen werden",
        synonyms: &["Fangtoleranz", "snap radius"],
        default: 10.0,
        min: 4.0,
        max: 30.0,
        unit: "px",
        presets: &[6.0, 8.0, 10.0, 14.0, 20.0],
        automatic: None,
        scopes: &[Scope::User],
        lockable: false,
        effect: Effect::View,
    },
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{args_to_patch, Settings};

    #[test]
    fn numeric_presets_and_range_match_the_command_and_saved_values() {
        let defaults = Settings::default();
        for (field, alias, definition, default) in [("grid", "rasterweite", &NUMBERS.grid, defaults.sheet.grid), ("snap_radius_px", "fangradius", &NUMBERS.snap_radius, defaults.sheet.snap_radius_px)]
        {
            assert_eq!(definition.default, default);
            assert_eq!(definition.sanitize(f64::NAN), default);
            let parse = |input: &str| args_to_patch(&[(alias.into(), input.into())]);
            for value in definition.presets.iter().copied().chain([definition.min, definition.max, default, 7.125]) {
                assert_eq!(parse(&value.to_string().replace('.', ",")).unwrap()["sheet"][field], value);
                assert_eq!(definition.sanitize(value), value);
            }
            for invalid in ["NaN", "inf", "7px", "-3", "0,1", "501"] {
                assert!(parse(invalid).unwrap_err().contains(definition.label));
            }
        }
        assert_eq!(NUMBERS.grid.sanitize(0.25), 0.0);
        assert_eq!(NUMBERS.grid.sanitize(501.0), 500.0);
    }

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
