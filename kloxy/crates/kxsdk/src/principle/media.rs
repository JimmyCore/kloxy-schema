//! Media lines of principle diagrams (heating, water, ventilation): name, colour, thickness and dash
//! of the line that joins two symbols. [`MEDIA`] is the starting point; the company keeps its own
//! table in `<company folder>/Medien.json` ([`MediaTable`], edited in the program) and every place
//! that offers or reads media uses that table. The line is an ordinary `Line` object with a style,
//! nothing else is stored: the medium of a line is read back from its colour, thickness and dash
//! (`MediaTable::medium_of`).

use kxewf::session::default_line_style;
use kxewf::style::{Attr, Style};
use kxmodel::edit::Stroke;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// A medium. The texts are `Cow`: the built-in list borrows, the company's table owns.
#[derive(Clone, Debug, PartialEq)]
pub struct Medium {
    pub name: Cow<'static, str>,
    /// short code for the text beside a line (`HV`, `KW`)
    pub short: Cow<'static, str>,
    pub group: Cow<'static, str>,
    /// 0xRRGGBB
    pub rgb: u32,
    /// line width in pt
    pub size: f64,
    /// EWF dash `on_off`, "0" = solid
    pub dash: Cow<'static, str>,
}

/// The built-in preset, as a const: `Cow::Borrowed` keeps it a static list.
const fn m(name: &'static str, short: &'static str, group: &'static str, rgb: u32, size: f64, dash: &'static str) -> Medium {
    Medium { name: Cow::Borrowed(name), short: Cow::Borrowed(short), group: Cow::Borrowed(group), rgb, size, dash: Cow::Borrowed(dash) }
}

/// Electrical lines are no medium: index 0 of the chooser is "Leitung" (black, thin).
pub static MEDIA: [Medium; 16] = [
    m("Heizung Vorlauf", "HV", "Wasser", 0xD03030, 2.0, "0"),
    m("Heizung Rücklauf", "HR", "Wasser", 0x2F5FB8, 2.0, "0"),
    m("Kaltwasser", "KW", "Wasser", 0x1E9AD6, 2.0, "0"),
    m("Warmwasser", "WW", "Wasser", 0xE07A10, 2.0, "0"),
    m("Zirkulation", "WWZ", "Wasser", 0xE07A10, 2.0, "8_4"),
    m("Kühlwasser Vorlauf", "KV", "Wasser", 0x12B5B0, 2.0, "0"),
    m("Kühlwasser Rücklauf", "KR", "Wasser", 0x0B6F9C, 2.0, "0"),
    m("Abwasser", "AW", "Wasser", 0x7A5A3A, 2.0, "8_4"),
    m("Aussenluft", "AUL", "Luft", 0x8FD14F, 3.0, "0"),
    m("Zuluft", "ZUL", "Luft", 0x2E9E4F, 3.0, "0"),
    m("Abluft", "ABL", "Luft", 0xA06A2C, 3.0, "0"),
    m("Fortluft", "FOL", "Luft", 0xA06A2C, 3.0, "10_5"),
    m("Umluft", "UML", "Luft", 0x808080, 3.0, "0"),
    m("Gas", "G", "Weitere", 0xD8B400, 2.0, "0"),
    m("Kältemittel", "KM", "Weitere", 0x8A4FB0, 2.0, "0"),
    m("Druckluft", "DL", "Weitere", 0x606060, 2.0, "0"),
];

/// The style of a line of this medium.
pub fn style(m: &Medium) -> Style {
    let mut s = default_line_style();
    s.set(Attr::Lsize, &kxmodel::num::fmt_num(m.size));
    s.set(Attr::Lcolor, &format!("&00{:06X}", m.rgb));
    if m.dash != "0" {
        s.set(Attr::Lkind, &m.dash);
    }
    s
}

/// The medium a line style belongs to in the built-in list (see [`MediaTable::medium_of`]).
pub fn medium_of(st: &Style) -> Option<&'static Medium> {
    find_in(&MEDIA, st)
}

/// The lengths of dash and gap of an EWF dash (`8_4`); empty for a solid line.
fn dash_lengths(dash: &str) -> Vec<f64> {
    let v: Vec<f64> = dash.split('_').filter_map(|s| s.trim().parse().ok()).collect();
    if v.len() >= 2 && v.iter().all(|x| *x > 0.0) {
        v
    } else {
        vec![]
    }
}

fn find_in<'a>(list: &'a [Medium], st: &Style) -> Option<&'a Medium> {
    let color = st.get(Attr::Lcolor)?.trim().to_uppercase();
    let rgb = u32::from_str_radix(color.strip_prefix('&')?.get(2..)?, 16).ok()?;
    let dash = st.lkind().trim().to_string();
    let dash = if dash.is_empty() { "0".to_string() } else { dash };
    list.iter().find(|m| m.rgb == rgb && (m.size - st.lsize()).abs() < 0.01 && m.dash == dash.as_str())
}

/// One medium in the company file: the colour as `#RRGGBB`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct FileMedium {
    name: String,
    #[serde(default)]
    short: String,
    #[serde(default)]
    group: String,
    color: String,
    #[serde(default = "two")]
    size: f64,
    #[serde(default = "solid")]
    dash: String,
}

fn two() -> f64 {
    2.0
}

fn solid() -> String {
    "0".into()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct FileTable {
    media: Vec<FileMedium>,
}

/// The media of the company: the built-in list until the company has its own file.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaTable {
    pub media: Vec<Medium>,
    /// the table comes from the company's file (else the built-in list)
    pub custom: bool,
}

impl Default for MediaTable {
    fn default() -> Self {
        MediaTable { media: MEDIA.to_vec(), custom: false }
    }
}

/// The file of the company table.
pub fn table_path(company: &Path) -> PathBuf {
    company.join("Medien.json")
}

impl MediaTable {
    /// Reads `<company>/Medien.json`; no file, or one that cannot be read, gives the built-in list.
    pub fn load(company: &Path) -> MediaTable {
        let Some(t) = std::fs::read_to_string(table_path(company)).ok().and_then(|s| serde_json::from_str::<FileTable>(&s).ok()) else { return MediaTable::default() };
        let media: Vec<Medium> = t
            .media
            .into_iter()
            .filter_map(|f| {
                let rgb = u32::from_str_radix(f.color.trim().trim_start_matches('#'), 16).ok()?;
                (!f.name.trim().is_empty()).then(|| Medium {
                    name: Cow::Owned(f.name.trim().to_string()),
                    short: Cow::Owned(f.short.trim().to_string()),
                    group: Cow::Owned(if f.group.trim().is_empty() { "Weitere".into() } else { f.group.trim().to_string() }),
                    rgb,
                    size: f.size,
                    dash: Cow::Owned(f.dash.trim().to_string()),
                })
            })
            .collect();
        if media.is_empty() {
            return MediaTable::default();
        }
        MediaTable { media, custom: true }
    }

    /// Saves through a temporary file.
    pub fn save(&self, company: &Path) -> Result<(), String> {
        std::fs::create_dir_all(company).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", company.display()))?;
        let t = FileTable {
            media: self
                .media
                .iter()
                .map(|m| FileMedium { name: m.name.to_string(), short: m.short.to_string(), group: m.group.to_string(), color: format!("#{:06X}", m.rgb), size: m.size, dash: m.dash.to_string() })
                .collect(),
        };
        let json = serde_json::to_string_pretty(&t).map_err(|e| e.to_string())?;
        let path = table_path(company);
        let tmp = path.with_extension("json.tmp~");
        std::fs::write(&tmp, json).map_err(|e| format!("Medientabelle nicht speicherbar: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("Medientabelle nicht speicherbar: {e}"))
    }

    /// The medium of a line style (colour, thickness and dash).
    pub fn medium_of(&self, st: &Style) -> Option<&Medium> {
        find_in(&self.media, st)
    }

    /// The medium of a stroke as a store keeps it (colour, thickness and dash lengths).
    pub fn medium_of_stroke(&self, st: &Stroke) -> Option<&Medium> {
        let rgb = (u32::from(st.color.0) << 16) | (u32::from(st.color.1) << 8) | u32::from(st.color.2);
        self.media.iter().find(|m| m.rgb == rgb && (m.size - st.width).abs() < 0.01 && dash_lengths(&m.dash) == st.dash)
    }

    /// The groups in the order they first appear.
    pub fn groups(&self) -> Vec<String> {
        let mut g: Vec<String> = Vec::new();
        for m in &self.media {
            if !g.iter().any(|x| *x == m.group) {
                g.push(m.group.to_string());
            }
        }
        g
    }

    /// What would make the table unusable: two media that look the same (a line could not tell
    /// them apart), an empty or doubled name, a line thinner than a wire (not read as a pipe).
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (i, a) in self.media.iter().enumerate() {
            if a.name.trim().is_empty() {
                out.push("Ein Medium hat keinen Namen.".to_string());
            }
            for b in &self.media[i + 1..] {
                if a.name == b.name {
                    out.push(format!("„{}“ gibt es zweimal.", a.name));
                }
                if a.rgb == b.rgb && (a.size - b.size).abs() < 0.01 && a.dash == b.dash {
                    out.push(format!("„{}“ und „{}“ sehen gleich aus (Farbe, Breite und Strich): eine Linie lässt sich nicht zuordnen.", a.name, b.name));
                }
            }
            if a.size < 0.99 {
                out.push(format!("„{}“ ist dünner als 1 pt: die Linie zählt nicht als Leitung.", a.name));
            }
            if a.dash == "5_3" {
                out.push(format!("„{}“ hat den Strich 5_3 (mechanische Verbindung): die Linie zählt nicht als Leitung.", a.name));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_medium_style_reads_back() {
        for m in &MEDIA {
            let found = medium_of(&style(m)).expect(&m.name);
            assert_eq!(found.name, m.name);
        }
    }

    #[test]
    fn media_are_wires_for_the_net_checks() {
        // lines of at least 1 pt that are not 5_3 take part in the nets, like any wire
        for m in &MEDIA {
            let st = style(m);
            assert!(st.lsize() >= 0.99 && st.lkind().trim() != "5_3", "{}", m.name);
        }
    }

    /// Two principle symbols on a sheet: their ports attract the wire tool, a medium line between two
    /// of them reads back as the medium.
    #[test]
    fn a_pipe_between_two_ports_snaps_and_reads_back() {
        use crate::testutil::{sample, vendor};
        use kxewf::library::SymbolFile;
        use kxmodel::library::Library;
        let (_scratch, dir) = sample("media-pipe");
        let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
        let mut s = kxewf::session::Session::open(&dir).unwrap();
        s.ensure_loaded(102).unwrap();
        let mut doc = s.doc(102).unwrap().clone();
        doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
        s.add_page_doc(50, doc, "Prinzip").unwrap();
        let load = |id: &str| SymbolFile::load(&hlk.find(id).unwrap()).unwrap();
        s.place_symbol(50, &load("KTM003"), [300.0, 600.0], None).unwrap();
        s.place_symbol(50, &load("KTY001"), [500.0, 600.0], None).unwrap();
        let ports = s.port_points(50);
        assert!(ports.len() >= 3, "pump and valve have ports: {ports:?}");
        let snap = s.snap_points(50);
        for (p, _) in &ports {
            assert!(snap.iter().any(|q| (q[0] - p[0]).abs() < 0.01 && (q[1] - p[1]).abs() < 0.01), "port {p:?} is a snap point");
        }
        // the right-most port of the pump to the left-most port of the valve
        let pump_out = ports.iter().filter(|(p, _)| p[0] < 400.0).map(|(p, _)| *p).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
        let valve_in = ports.iter().filter(|(p, _)| p[0] > 400.0).map(|(p, _)| *p).min_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
        let hv = MEDIA.iter().find(|m| m.short == "HV").unwrap();
        let i = s.add_line(50, pump_out, valve_in, &style(hv)).unwrap();
        let o = s.doc(50).unwrap().obj(i).unwrap();
        assert_eq!(medium_of(&o.style).map(|m| m.short.as_ref()), Some("HV"));
        assert_eq!(o.raw_nums("line").unwrap(), vec![pump_out[0], pump_out[1], valve_in[0], valve_in[1]]);
    }

    #[test]
    fn colours_are_distinct_enough() {
        let mut seen: Vec<(u32, &str, &str)> = MEDIA.iter().map(|m| (m.rgb, m.dash.as_ref(), m.name.as_ref())).collect();
        seen.sort();
        for w in seen.windows(2) {
            assert!(w[0].0 != w[1].0 || w[0].1 != w[1].1, "{} and {} look the same", w[0].2, w[1].2);
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sgpt_media_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_company_table_is_saved_read_and_falls_back_to_the_preset() {
        let d = temp("table");
        let t = MediaTable::load(&d);
        assert!(!t.custom && t.media.len() == MEDIA.len(), "no file: the built-in list");
        // the company adds a medium and drops the gas
        let mut mine = t.clone();
        mine.media.retain(|m| m.name != "Gas");
        mine.media.push(Medium { name: Cow::Owned("Sole Vorlauf".into()), short: Cow::Owned("SV".into()), group: Cow::Owned("Wasser".into()), rgb: 0x112233, size: 2.5, dash: Cow::Owned("0".into()) });
        mine.save(&d).unwrap();
        let back = MediaTable::load(&d);
        assert!(back.custom);
        assert_eq!(
            back.media,
            mine.media
                .iter()
                .map(|m| Medium {
                    name: Cow::Owned(m.name.to_string()),
                    short: Cow::Owned(m.short.to_string()),
                    group: Cow::Owned(m.group.to_string()),
                    rgb: m.rgb,
                    size: m.size,
                    dash: Cow::Owned(m.dash.to_string())
                })
                .collect::<Vec<_>>()
        );
        // a line of the new medium reads back, the dropped medium does not
        let sole = back.media.iter().find(|m| m.name == "Sole Vorlauf").unwrap();
        assert_eq!(back.medium_of(&style(sole)).map(|m| m.name.to_string()), Some("Sole Vorlauf".to_string()));
        let gas = MEDIA.iter().find(|m| m.name == "Gas").unwrap();
        assert!(back.medium_of(&style(gas)).is_none());
        assert!(back.groups().contains(&"Wasser".to_string()));
        // a broken file gives the preset again, never an empty table
        std::fs::write(table_path(&d), "{ kaputt").unwrap();
        assert!(!MediaTable::load(&d).custom);
        std::fs::write(table_path(&d), r#"{"media":[]}"#).unwrap();
        assert!(!MediaTable::load(&d).custom);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_table_names_what_would_not_work() {
        assert!(MediaTable::default().problems().is_empty(), "{:?}", MediaTable::default().problems());
        let mut t = MediaTable::default();
        let mut twin = t.media[0].clone();
        twin.name = Cow::Owned("Heizung Vorlauf 2".into());
        t.media.push(twin);
        let mut thin = t.media[1].clone();
        thin.name = Cow::Owned("Dünn".into());
        thin.rgb = 0x010203;
        thin.size = 0.5;
        t.media.push(thin);
        let mut same = t.media[2].clone();
        same.rgb = 0x040506;
        same.dash = Cow::Owned("5_3".into());
        t.media.push(same.clone());
        t.media.push(same);
        let texts = t.problems();
        assert!(texts.iter().any(|x| x.contains("sehen gleich aus") && x.contains("Heizung Vorlauf")), "{texts:?}");
        assert!(texts.iter().any(|x| x.contains("Dünn") && x.contains("1 pt")));
        assert!(texts.iter().any(|x| x.contains("5_3")));
        assert!(texts.iter().any(|x| x.contains("zweimal")));
    }
}
