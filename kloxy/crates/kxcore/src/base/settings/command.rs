//! The command `app.settings`.

use super::*;
use crate::commands::CommandOut;
use std::path::Path;

fn truth(v: &str) -> Result<bool, String> {
    match v.trim().to_lowercase().as_str() {
        "1" | "ja" | "j" | "true" | "an" | "ein" | "yes" => Ok(true),
        "0" | "nein" | "n" | "false" | "aus" | "no" => Ok(false),
        other => Err(format!("„{other}“ ist weder ja noch nein.")),
    }
}

/// Maps keys of `app.settings` to a patch. Keys: `theme` (system|hell|dunkel), `farbschema` (standard|feldbus|dracula), `blatt` (hell|dunkel|wie),
/// `scrollen` (fliessend|seite), `raster` (points, 0 = page), `rasterform` (punkte|kreuze|linien), `fadenkreuz` (klein|ganz|aus), `fangradius` (4 to 30 pixels), `rasterfleck` (ja/nein), `anschluesse`, `punkte`,
/// `spur`, `pfade`, `anschlusspunkte`, `kennzeichen`, `kreuzend`, `hilfslinien`, `kloxy` (each ja/nein), `bibliothek` (adds a folder), `formulare`, `katalog`, `medien`,
/// `firma`, `artikeldaten`, `vorlage` (folders, empty = default).
pub fn args_to_patch(args: &[(String, String)]) -> Result<Value, String> {
    let mut ui = serde_json::Map::new();
    let mut sheet = serde_json::Map::new();
    let mut paths = serde_json::Map::new();
    for (k, v) in args {
        let v = v.trim();
        match k.as_str() {
            "theme" => {
                let n = match v.to_lowercase().as_str() {
                    "system" | "0" => 0,
                    "hell" | "light" | "1" => 1,
                    "dunkel" | "dark" | "2" => 2,
                    _ => return Err(format!("Theme „{v}“: system, hell oder dunkel.")),
                };
                ui.insert("theme_mode".into(), n.into());
            }
            "blatt" | "papier" => {
                let n = match v.to_lowercase().as_str() {
                    "hell" | "weiss" | "0" => 0,
                    "dunkel" | "1" => 1,
                    "wie" | "oberflaeche" | "oberfläche" | "2" => 2,
                    _ => return Err(format!("Blattfarbe „{v}“: hell, dunkel oder wie (Oberfläche).")),
                };
                ui.insert("paper".into(), n.into());
            }
            "farbschema" | "schema" => {
                let m = v.to_lowercase();
                if !SCHEMES.contains(&m.as_str()) {
                    return Err(format!("Farbschema „{v}“: standard, feldbus oder dracula."));
                }
                ui.insert("scheme".into(), m.into());
            }
            "scrollen" | "scroll" => {
                let m = v.to_lowercase();
                if !SCROLL_MODES.contains(&m.as_str()) {
                    return Err(format!("Scrollen „{v}“: fliessend oder seite."));
                }
                ui.insert("scroll".into(), m.into());
            }
            "raster" | "rasterweite" => {
                let g: f64 = v.replace(',', ".").parse().map_err(|_| format!("Rasterweite „{v}“ ist keine Zahl."))?;
                if !g.is_finite() || g < 0.0 || (g > 0.0 && g < 0.5) || g > 500.0 {
                    return Err("Rasterweite: 0 (wie das Blatt) oder 0,5 bis 500 Punkte.".into());
                }
                sheet.insert("grid".into(), g.into());
            }
            "rasterform" | "rasterstil" => {
                let m = v.to_lowercase();
                if !GRID_STYLES.contains(&m.as_str()) {
                    return Err(format!("Rasterform „{v}“: punkte, kreuze oder linien."));
                }
                sheet.insert("grid_style".into(), m.into());
            }
            "fadenkreuz" => {
                let m = v.to_lowercase();
                if !CROSSHAIRS.contains(&m.as_str()) {
                    return Err(format!("Fadenkreuz „{v}“: klein, ganz oder aus."));
                }
                sheet.insert("crosshair".into(), m.into());
            }
            "fangradius" => {
                let r: f64 = v.replace(',', ".").parse().map_err(|_| format!("Fangradius „{v}“ ist keine Zahl."))?;
                if !r.is_finite() || !(4.0..=30.0).contains(&r) {
                    return Err("Fangradius: 4 bis 30 Bildschirmpixel.".into());
                }
                sheet.insert("snap_radius_px".into(), r.into());
            }
            "rasterfleck" => {
                sheet.insert("local_grid".into(), truth(v)?.into());
            }
            "anschluesse" | "anschlüsse" | "fangen" => {
                sheet.insert("pin_snap".into(), truth(v)?.into());
            }
            "punkte" | "verbindungspunkte" => {
                sheet.insert("auto_dots".into(), truth(v)?.into());
            }
            "spur" => {
                sheet.insert("track".into(), truth(v)?.into());
            }
            "pfade" => {
                sheet.insert("show_paths".into(), truth(v)?.into());
            }
            "anschlusspunkte" => {
                sheet.insert("pins_always".into(), truth(v)?.into());
            }
            "kennzeichen" => {
                sheet.insert("retag".into(), truth(v)?.into());
            }
            "kreuzend" | "rahmen" => {
                sheet.insert("crossing_select".into(), truth(v)?.into());
            }
            "hilfslinien" | "ausrichten" => {
                sheet.insert("align_guides".into(), truth(v)?.into());
            }
            "kloxy" | "mitkloxy" => {
                sheet.insert("work_on_kloxy".into(), truth(v)?.into());
            }
            "formulare" => {
                paths.insert("forms_dir".into(), v.into());
            }
            "katalog" => {
                paths.insert("catalog_dir".into(), v.into());
            }
            "medien" => {
                paths.insert("media_dir".into(), v.into());
            }
            "firma" => {
                paths.insert("company_dir".into(), v.into());
            }
            "artikeldaten" => {
                paths.insert("articles_dir".into(), v.into());
            }
            "vorlage" => {
                paths.insert("template_project".into(), v.into());
            }
            "bibliothek" => {
                let mut libs = current().paths.libraries;
                if !v.is_empty() && !libs.iter().any(|l| l == v) {
                    libs.push(v.to_string());
                }
                paths.insert("libraries".into(), libs.into());
            }
            "" => {}
            other => return Err(format!("Einstellung „{other}“ gibt es nicht.")),
        }
    }
    let mut p = serde_json::Map::new();
    for (name, m) in [("ui", ui), ("sheet", sheet), ("paths", paths)] {
        if !m.is_empty() {
            p.insert(name.into(), Value::Object(m));
        }
    }
    Ok(Value::Object(p))
}

/// One sentence for the message: the state in short.
pub fn summary(s: &Settings) -> String {
    let theme = ["System", "hell", "dunkel"][s.ui.theme_mode.min(2) as usize];
    let grid = if s.sheet.grid > 0.0 { format!("{} pt", kxewf::num::fmt_num(s.sheet.grid)) } else { "wie das Blatt".into() };
    format!(
        "Einstellungen: Theme {theme}, Scrollen {}, Raster {grid} ({}), Anschlüsse fangen {}, Verbindungspunkte automatisch {}.",
        s.ui.scroll,
        s.sheet.grid_style,
        if s.sheet.pin_snap { "ja" } else { "nein" },
        if s.sheet.auto_dots { "ja" } else { "nein" }
    )
}

/// Keys of `app.settings` whose value is a path.
const PATH_KEYS: [&str; 7] = ["bibliothek", "formulare", "katalog", "medien", "firma", "artikeldaten", "vorlage"];

/// `app.settings`: without argument reports the state, with `key=value;…` changes it (and saves).
pub fn command(w: &crate::workspace::Workspace, arg: Option<&str>) -> CommandOut {
    let mk = |ok: bool, m: String| crate::out::out_plain(w, ok, m);
    let args = crate::base::args::parse_args(arg);
    if args.is_empty() {
        return mk(true, summary(&current()));
    }
    // AI calls may set folders only to allowed places (project folder, %APPDATA%\kloxy, company, catalog)
    if crate::docs::projdata::ai_origin() {
        for (k, v) in &args {
            if PATH_KEYS.contains(&k.as_str()) && !v.trim().is_empty() {
                if let Err(e) = crate::docs::projdata::path_allowed(w, Path::new(v.trim())) {
                    return mk(false, e);
                }
            }
        }
    }
    match args_to_patch(&args).and_then(|p| update(&p)) {
        Ok(s) => mk(true, summary(&s)),
        Err(e) => mk(false, e),
    }
}
