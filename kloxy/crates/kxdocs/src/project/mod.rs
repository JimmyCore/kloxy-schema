//! Project data, settings, company profile and translation tables: what the dialogs „Projektdaten“, „Einstellungen“,
//! „Firmenprofil“ and „Übersetzen“ read, and the checked plans they apply. Works on the sidecar
//! (`KProject`) and folders, or on the models of a kloxy schematic; undo steps, the tag rule and saving the sidecar are the caller's.

mod company;
mod data;
mod settings;
mod translate;

pub use company::{company_summary, copy_logo, load_company, save_company, set_logo};
pub use data::{attribute_list, check_targets, find_attr, kloxy_attributes, kloxy_data, no_project_data, FieldChoice, ProjectData};
pub use settings::{no_project_settings, plan_settings, settings_kloxy, settings_summary, ProjectSettings, RuleSwitch, SettingsPlan, OPTION_WORDS};
pub use translate::{find_table, plan_translation, table_roots, tables_in, translated_items, TransPlan, TransResult, TransTable};
