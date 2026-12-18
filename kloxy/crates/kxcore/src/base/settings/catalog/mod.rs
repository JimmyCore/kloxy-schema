//! Every setting of the program, by area. One definition each; the window, the search, the command line and the AI read
//! this list.

use super::def::{Automatic, Opt};
use super::setting::Def;

mod company;
mod program;
mod project;

pub use company::*;
pub use program::*;
pub use project::*;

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
    &UI_ACCENT,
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
    &PATHS_LIBRARIES,
    &PATHS_FORMS_DIR,
    &PATHS_TEMPLATE_PROJECT,
    &PATHS_ARTICLES_DIR,
    &PATHS_CATALOG_DIR,
    &PATHS_MEDIA_DIR,
    &PATHS_COMPANY_DIR,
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
    &COMPANY_ATTRIBUTES,
    &COMPANY_LOGO_LINES,
    &COMPANY_LOGO_SIZE,
    &COMPANY_LOGO_BOLD,
    &COMPANY_LOGO_IMAGE,
    &COMPANY_AUTO_APPLY,
    &SHEETS_FORM,
    &SHEETS_TYPE_FORMS,
    &SHEETS_TYPE_DCCS,
    &SYMBOLS_LABEL_TEMPLATES,
    &PRINCIPLE_TEMPLATES,
    &CHECKS_TEXTS,
    &CHECKS_WIRES,
    &CHECKS_GRID,
    &CHECKS_TERMINALS,
    &CHECKS_BANDS,
    &CHECKS_TAGS,
    &CHECKS_SYMBOLS,
    &STANDARD_TEXTS,
    &NEW_SCHEMATIC_FORMAT,
    &STANDARD_WIRE_WIDTH,
    &STANDARD_PIN_GRID,
    &STANDARD_TERMINAL_TOLERANCE,
    &STANDARD_BANDS,
    &STANDARD_TAG_PROFILE,
    &STANDARD_SYMBOL_MAP,
    &STANDARD_SYMBOL_ROLES,
    &STANDARD_SYMBOL_SCALES,
    &STANDARD_FOLDERS,
    &STANDARD_LAYOUT,
    &CATALOG_SIGNAL_KINDS,
    &CHANNELS_AKS,
    &PROJECT_NORM,
    &PROJECT_TAG_FORMAT,
    &PROJECT_MAX_SHEET,
    &PROJECT_VIEW_OPTIONS,
    &PROJECT_HIDE,
    &TAGS_RULE,
    &PLANTS_CODE_SCOPE,
    &GENERATION_BACNET_FIRST,
    &GENERATION_SHEET_STRUCTURE,
    &GENERATION_BUS_RULES,
    &TAGS_PATTERN,
    &TAGS_REORDER,
    &TAGS_SPLIT_STRIPS,
    &TAGS_RUNNING_CABLES,
    &REVISIONS_SCHEME,
    &REVISIONS_WIDTH,
    &REVISIONS_LIST,
    &REVISIONS_STATUSES,
    &REVISIONS_BASE_INDEX,
    &REVISIONS_INDEX_CHANGED_ONLY,
    &REVISIONS_SHEET_ENABLED,
    &REVISIONS_TITLE_BLOCK,
    &REVISIONS_CLOUDS,
    &REVISIONS_SHEET_TITLE,
    &REVISIONS_AUTHOR,
    &PLC_SPARE_CHANNELS,
    &PLC_SET_CONFIG,
    &ELECTRICAL_RAIL_SETS,
    &CHECKS_STRUCTURE_CLASSES,
    &NORM_CONDUCTOR_COLOURS,
    &NORM_DOCUMENT_ORDER,
    &NORM_REQUIRED_DOCUMENTS,
    &NORM_COVER_WORDS,
    &NORM_FREE_TITLE_FIELDS,
    &NORM_TITLE_BLOCK_FIELDS,
];
