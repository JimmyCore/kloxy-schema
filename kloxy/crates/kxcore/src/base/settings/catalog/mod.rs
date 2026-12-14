//! Every setting of the program, by area. One definition each; the window, the search, the command line and the AI read
//! this list.

use super::def::{Automatic, Opt};
use super::setting::Def;

mod program;

pub use program::*;

/// A choice option.
pub(super) const fn opt(value: &'static str, label: &'static str) -> Opt {
    Opt { value, label, words: &[] }
}

/// A choice option the command line also knows by other words.
pub(super) const fn opt_w(value: &'static str, label: &'static str, words: &'static [&'static str]) -> Opt {
    Opt { value, label, words }
}

pub(super) const fn automatic(value: f64, label: &'static str) -> Automatic {
    Automatic { value, label }
}

/// A field of the user's settings file.
macro_rules! user {
    ($group:ident . $field:ident) => {
        Some(super::super::setting::UserField { get: |s| s.$group.$field.clone(), set: |s, v| s.$group.$field = v })
    };
}
pub(super) use user;

/// Every setting.
pub static ALL: &[&dyn Def] = &[
    &UI_THEME_MODE,
    &UI_PAPER,
    &UI_SCROLL,
    &UI_SCHEME,
    &SHEET_GRID,
    &SHEET_GRID_STYLE,
    &SHEET_CROSSHAIR,
    &SHEET_SNAP_RADIUS,
    &SHEET_LOCAL_GRID,
    &SHEET_PIN_SNAP,
    &SHEET_AUTO_DOTS,
    &SHEET_TRACK,
    &SHEET_SHOW_PATHS,
    &SHEET_PINS_ALWAYS,
    &SHEET_RETAG,
    &SHEET_CROSSING_SELECT,
    &SHEET_ALIGN_GUIDES,
    &SHEET_WORK_ON_KLOXY,
    &PATHS_LIBRARIES,
    &PATHS_FORMS_DIR,
    &PATHS_TEMPLATE_PROJECT,
    &PATHS_ARTICLES_DIR,
    &PATHS_CATALOG_DIR,
    &PATHS_MEDIA_DIR,
    &PATHS_COMPANY_DIR,
    &PATHS_CATALOG_MANAGER,
    &PATHS_STANDARD_MANAGER,
    &SYMBOLS_LIBRARIES,
    &SYMBOLS_SHOW_DUPLICATES,
    &SYMBOLS_FAVS,
    &SYMBOLS_RECENT,
    &SYMBOLS_USES,
    &TASKS_MODE,
    &TASKS_PLAN_MULTI,
    &TASKS_ALLOW_AUTO,
    &TASKS_COST_LIMIT,
    &TASKS_DAY_LIMIT,
    &TASKS_NOTIFY,
    &NUMBERING_TERMINAL_INSERT,
];
