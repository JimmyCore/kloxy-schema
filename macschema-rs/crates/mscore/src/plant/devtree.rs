//! Gerätebaum und Objektliste für die linke Spalte (Logik aus `msedit`: shell/devices.rs):
//!
//! * `device_tree`: die Geräte des Projekts nach Art, dann nach Kennzeichen, darunter ihre Symbole mit Lage
//!   (nur lesend, aus den Abschnitten KENNZEICHEN und SYMBOLS von `main.ewm`).
//! * `page_objects`: die Objekte eines Blatts nach Typ (Geräte, Leitungen, Texte, Formen, Punkte); jede Zeile nennt
//!   die Objektnummern, die ein Klick wählt, und die Stelle auf dem Blatt.
//! * `locate_symbol`: Blatt und Objektnummern des Geräts zu einem Symbol des Projekts.
//!
//! Die AKS-Sicht (Navigator) liefert `Workspace::nav_rows` (`mscore::project`).

use crate::workspace::Workspace;
use msformat::project::rec_index;
use msformat::style::base_kind;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};

/// Ein Symbol eines Geräts im Baum.
#[derive(Serialize, Clone, Debug)]
pub struct DevRow {
    pub sym: i64,
    pub name: String,
    pub sign: String,
    pub typ: String,
    pub lage: String,
    pub page: Option<i64>,
}

/// Ein Kennzeichen mit seinen Symbolen.
#[derive(Serialize, Clone, Debug)]
pub struct DevTag {
    pub label: String,
    /// `=Anlage +Ort`
    pub place: String,
    pub rows: Vec<DevRow>,
}

#[derive(Serialize, Clone, Debug)]
pub struct DevGroup {
    pub title: &'static str,
    pub tags: Vec<DevTag>,
}

#[derive(Serialize, Clone, Debug)]
pub struct DevTree {
    /// der Baum gilt nur für Projekte (.ewf)
    pub is_project: bool,
    pub groups: Vec<DevGroup>,
    /// Zahl der Kennzeichen insgesamt
    pub total: usize,
}

const TITLES: [&str; 5] = ["Geräte", "Abgänge", "Klemmen", "Kabel", "Weitere"];

fn category(kind: &str) -> usize {
    match kind.get(1..4).unwrap_or("") {
        "Ger" => 0,
        "Abb" => 1,
        "Kle" => 2,
        "Kab" => 3,
        _ => 4,
    }
}

/// Sortiert „Q2“ vor „Q10“.
fn natural_key(s: &str) -> (String, u64, String) {
    let letters: String = s.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let rest = &s[letters.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let tail = rest[digits.len()..].to_string();
    (letters.to_lowercase(), digits.parse().unwrap_or(0), tail)
}

/// Eine Zeile der Objektliste.
#[derive(Serialize, Clone, Debug)]
pub struct ObjRow {
    /// Objektnummern, die ein Klick wählt (ein Gerät mit allen Teilen, eine Leitung mit allen Stücken)
    pub ids: Vec<usize>,
    pub label: String,
    pub sub: String,
    /// Mitte des Objekts auf dem Blatt
    pub at: [f64; 2],
}

/// Objekte einer Art.
#[derive(Serialize, Clone, Debug)]
pub struct ObjGroup {
    /// `device`, `wire`, `text`, `shape`, `point`
    pub kind: &'static str,
    pub title: &'static str,
    /// Zahl der Objekte (mehr als `rows`, wenn die Liste gekürzt ist)
    pub total: usize,
    pub rows: Vec<ObjRow>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct PageObjects {
    pub page: i64,
    pub groups: Vec<ObjGroup>,
}

/// Mehr Zeilen je Art zeigt die Liste nicht.
const ROWS_MAX: usize = 300;

fn centre(b: [f64; 4]) -> [f64; 2] {
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

fn union(a: Option<[f64; 4]>, b: [f64; 4]) -> Option<[f64; 4]> {
    Some(match a {
        Some(x) => [x[0].min(b[0]), x[1].min(b[1]), x[2].max(b[2]), x[3].max(b[3])],
        None => b,
    })
}

impl Workspace {
    /// Gerätebaum des Projekts: Art › Kennzeichen › Symbole. Einzelblätter haben keinen.
    pub fn device_tree(&self) -> DevTree {
        let Some(p) = self.session.as_ref().and_then(|s| s.project()) else { return DevTree { is_project: false, groups: vec![], total: 0 } };
        let mut groups: Vec<DevGroup> = TITLES.iter().map(|t| DevGroup { title: t, tags: Vec::new() }).collect();
        let mut by_ken: HashMap<i64, (usize, usize)> = HashMap::new();
        for k in p.kens() {
            let txt = k.get_str("txt").unwrap_or_default();
            let kind = k.get_str("kind").unwrap_or_default();
            let (anl, ort) = (k.get_str("anl").unwrap_or_default(), k.get_str("ort").unwrap_or_default());
            let mut place = String::new();
            if !anl.trim().is_empty() {
                place.push('=');
                place.push_str(anl.trim());
            }
            if !ort.trim().is_empty() {
                if !place.is_empty() {
                    place.push(' ');
                }
                place.push('+');
                place.push_str(ort.trim());
            }
            let cat = category(&kind);
            let label = if txt.trim().is_empty() { "(ohne Kennz.)".to_string() } else { format!("-{}", txt.trim()) };
            groups[cat].tags.push(DevTag { label, place, rows: Vec::new() });
            by_ken.insert(rec_index(k), (cat, groups[cat].tags.len() - 1));
        }
        for s in p.symbols() {
            let Some(ken) = s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) else { continue };
            let Some(&(cat, ti)) = by_ken.get(&ken) else { continue };
            let lage = s.get_str("lage").unwrap_or_default().trim().to_string();
            let page = lage.split('.').next().and_then(|n| n.trim().parse::<i64>().ok()).filter(|n| *n > 0);
            groups[cat].tags[ti].rows.push(DevRow {
                sym: rec_index(s),
                name: s.get_str("name").unwrap_or_default().trim().to_string(),
                sign: s.get_str("sign").unwrap_or_default().trim().to_string(),
                typ: s.get_str("typ").unwrap_or_default().trim().to_string(),
                lage,
                page,
            });
        }
        for g in &mut groups {
            g.tags.retain(|t| !t.rows.is_empty());
            g.tags.sort_by(|a, b| natural_key(a.label.trim_start_matches('-')).cmp(&natural_key(b.label.trim_start_matches('-'))));
            for t in &mut g.tags {
                t.rows.sort_by(|a, b| a.page.cmp(&b.page).then_with(|| a.lage.cmp(&b.lage)));
            }
        }
        groups.retain(|g| !g.tags.is_empty());
        let total = groups.iter().map(|g| g.tags.len()).sum();
        DevTree { is_project: true, groups, total }
    }

    /// Das Gerät zum Symbol `sym` auf Blatt `page`: alle Objektnummern der Gruppe (leer, wenn es nicht dort steht).
    pub fn locate_symbol(&self, page: i64, sym: i64) -> Vec<usize> {
        let Some(d) = self.session.as_ref().and_then(|s| s.doc(page)) else { return vec![] };
        for (a, b) in d.groups() {
            if d.objects[a..=b].iter().any(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(sym)) {
                return (a..=b).collect();
            }
        }
        vec![]
    }

    /// Objekte des Blatts nach Typ. Formularteile (gesperrte Rahmen, Schriftfeld) fehlen.
    pub fn page_objects(&self, page: i64) -> PageObjects {
        let mut res = PageObjects { page, groups: vec![] };
        let Some(s) = self.session.as_ref() else { return res };
        let Some(doc) = s.doc(page) else { return res };
        let groups = doc.groups();
        let in_group = |i: usize| groups.iter().any(|(a, b)| *a <= i && i <= *b);
        let mut dev = ObjGroup { kind: "device", title: "Geräte", total: 0, rows: vec![] };
        let mut wire = ObjGroup { kind: "wire", title: "Leitungen", total: 0, rows: vec![] };
        let mut text = ObjGroup { kind: "text", title: "Texte", total: 0, rows: vec![] };
        let mut shape = ObjGroup { kind: "shape", title: "Formen", total: 0, rows: vec![] };
        let mut point = ObjGroup { kind: "point", title: "Verbindungspunkte", total: 0, rows: vec![] };
        // Geräte: jede Gruppe mit Kennzeichen oder Symbol
        for (a, b) in &groups {
            let objs = &doc.objects[*a..=*b];
            let Some(symb) = objs.iter().find(|o| o.raw_kind() == "Symb") else { continue };
            let tag = objs.iter().find(|o| o.raw_kind() == "sKen").and_then(|o| o.text()).unwrap_or_default().replace('\n', " ").trim().to_string();
            let sym = symb.raw_int("sym").and_then(|id| s.project().and_then(|p| p.sym(id)));
            let name = sym.and_then(|r| r.get_str("name")).unwrap_or_default().trim().to_string();
            let kind = symb.raw_get("kind").unwrap_or_default().trim().to_string();
            let bb = objs.iter().filter_map(|o| o.bbox()).fold(None, union);
            dev.total += 1;
            if dev.rows.len() < ROWS_MAX {
                dev.rows.push(ObjRow {
                    ids: (*a..=*b).collect(),
                    label: if tag.is_empty() { "(ohne Kennzeichen)".into() } else { tag },
                    sub: if name.is_empty() { kind } else { name },
                    at: bb.map(centre).unwrap_or([0.0, 0.0]),
                });
            }
        }
        // einzelne Objekte ausserhalb der Gruppen
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        for (i, o) in doc.objects.iter().enumerate() {
            if in_group(i) || seen.contains(&i) || o.is_locked() {
                continue;
            }
            let k = o.raw_kind();
            let base = base_kind(&k);
            match base {
                "Line" if !k.ends_with("_arr") => {
                    let chain = {
                        let c = s.wire_chain(page, i);
                        if c.is_empty() {
                            vec![i]
                        } else {
                            c
                        }
                    };
                    seen.extend(chain.iter().copied());
                    wire.total += 1;
                    if wire.rows.len() < ROWS_MAX {
                        let (mut len, mut bb) = (0.0, None);
                        for &j in &chain {
                            if let Some(v) = doc.objects.get(j).and_then(|x| x.raw_nums("line")).filter(|v| v.len() >= 4) {
                                len += ((v[2] - v[0]).powi(2) + (v[3] - v[1]).powi(2)).sqrt();
                                bb = union(bb, [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])]);
                            }
                        }
                        wire.rows.push(ObjRow {
                            ids: chain.clone(),
                            label: "Leitung".into(),
                            sub: format!("{} Stück{}, {} pt", chain.len(), if chain.len() == 1 { "" } else { "e" }, len.round()),
                            at: bb.map(centre).unwrap_or([0.0, 0.0]),
                        });
                    }
                }
                "Text" => {
                    let t = o.text().unwrap_or_default();
                    let first = t.lines().next().unwrap_or_default().trim().to_string();
                    if first.is_empty() {
                        continue;
                    }
                    text.total += 1;
                    if text.rows.len() < ROWS_MAX {
                        text.rows.push(ObjRow { ids: vec![i], label: first.chars().take(60).collect(), sub: String::new(), at: o.bbox().map(centre).unwrap_or([0.0, 0.0]) });
                    }
                }
                "Point" => {
                    point.total += 1;
                    if point.rows.len() < ROWS_MAX {
                        let at = o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]).unwrap_or([0.0, 0.0]);
                        point.rows.push(ObjRow { ids: vec![i], label: "Punkt".into(), sub: format!("{} / {}", at[0].round(), at[1].round()), at });
                    }
                }
                "Rect" | "RRect" | "Oval" | "Arc" | "Poly" | "Line" => {
                    let name = match (base, k.ends_with("_arr")) {
                        ("Line", _) => "Pfeillinie",
                        ("Rect", _) => "Rechteck",
                        ("RRect", _) => "Rundeck",
                        ("Oval", _) => "Oval",
                        ("Arc", _) => "Bogen",
                        _ => "Vieleck",
                    };
                    shape.total += 1;
                    if shape.rows.len() < ROWS_MAX {
                        shape.rows.push(ObjRow { ids: vec![i], label: name.into(), sub: String::new(), at: o.bbox().map(centre).unwrap_or([0.0, 0.0]) });
                    }
                }
                _ => {}
            }
        }
        // geordnet von oben nach unten, dann links nach rechts (y wächst nach oben)
        for g in [&mut dev, &mut wire, &mut text, &mut shape, &mut point] {
            g.rows.sort_by(|a, b| b.at[1].round().total_cmp(&a.at[1].round()).then(a.at[0].total_cmp(&b.at[0])));
        }
        res.groups = [dev, wire, text, shape, point].into_iter().filter(|g| g.total > 0).collect();
        res
    }
}
