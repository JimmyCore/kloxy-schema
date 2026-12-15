//! The command `app.settings`.

use super::*;
use crate::commands::CommandOut;
use std::path::Path;

/// The setting of the user a command word names (`raster`, `theme` …).
fn by_word(word: &str) -> Option<&'static dyn Def> {
    let word = word.to_lowercase();
    ALL.iter().copied().find(|d| d.has_scope(Scope::User) && d.meta().words.iter().any(|w| *w == word))
}

/// Maps the words of `app.settings` to a patch shaped like the settings file. The words are those of the definitions
/// (`raster`, `rasterform`, `theme`, `fangradius`, `bibliothek` adds a folder, `firma` …); the values are read by the kind of
/// the setting.
pub fn args_to_patch(args: &[(String, String)]) -> Result<Value, String> {
    let mut patch = serde_json::Map::new();
    for (k, v) in args {
        if k.is_empty() {
            continue;
        }
        let d = by_word(k).ok_or_else(|| format!("Einstellung „{k}“ gibt es nicht."))?;
        let mut value = d.parse_text(v)?;
        if matches!(d.kind(), Kind::List) {
            // one more item for the list
            let mut items = d.user_json(&current()).and_then(|v| v.as_array().cloned()).unwrap_or_default();
            if let Some(item) = value.as_array().and_then(|a| a.first()).filter(|i| i.as_str().is_some_and(|s| !s.is_empty())) {
                if !items.contains(item) {
                    items.push(item.clone());
                }
            }
            value = Value::Array(items);
        }
        let (group, field) = d.meta().key.split_once('.').expect("settings of the user are group.field");
        patch.entry(group).or_insert_with(|| Value::Object(Default::default())).as_object_mut().expect("object").insert(field.into(), value);
    }
    Ok(Value::Object(patch))
}

/// One sentence for the message: the state in short.
pub fn summary(s: &Settings) -> String {
    let theme = ["System", "hell", "dunkel"][s.ui.theme_mode.min(2) as usize];
    let grid = if s.sheet.grid > 0.0 { format!("{} pt", kxmodel::num::fmt_num(s.sheet.grid)) } else { "wie das Blatt".into() };
    format!(
        "Einstellungen: Theme {theme}, Scrollen {}, Raster {grid} ({}), Anschlüsse fangen {}, Verbindungspunkte automatisch {}.",
        s.ui.scroll,
        s.sheet.grid_style,
        if s.sheet.pin_snap { "ja" } else { "nein" },
        if s.sheet.auto_dots { "ja" } else { "nein" }
    )
}

/// Does the word of `app.settings` name a folder or a file?
fn is_path_word(word: &str) -> bool {
    by_word(word).is_some_and(|d| matches!(d.kind(), Kind::Path { .. } | Kind::List))
}

/// `app.settings`: without argument reports the state, with `key=value;…` changes it (and saves).
pub fn command(w: &mut crate::workspace::Workspace, arg: Option<&str>) -> CommandOut {
    let mk = |ok: bool, m: String| crate::out::out_plain(w, ok, m);
    let args = crate::base::args::parse_args(arg);
    if args.is_empty() {
        return mk(true, summary(&current()));
    }
    // AI calls may set folders only to allowed places (project folder, %APPDATA%\kloxy, company, catalog)
    if crate::docs::projdata::ai_origin() {
        for (k, v) in &args {
            if is_path_word(k) && !v.trim().is_empty() {
                if let Err(e) = crate::docs::projdata::path_allowed(w, Path::new(v.trim())) {
                    return mk(false, e);
                }
            }
        }
    }
    let previous_company = company_dir();
    let result = args_to_patch(&args).and_then(|p| update(&p));
    if company_dir() != previous_company {
        w.doc.refresh_numbering();
    }
    match result {
        Ok(s) => crate::out::out_plain(w, true, summary(&s)),
        Err(e) => crate::out::no(w, e),
    }
}
