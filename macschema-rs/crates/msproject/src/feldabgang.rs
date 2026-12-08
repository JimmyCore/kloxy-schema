//! Feldabgang (Plan F4): Klemmen, Kabel und Feldgerät übereinander in einem Pfad, in festen Bändern.
//!
//! Aufbau (Antwort des Nutzers 2026-11-24: „Klemmen und Feldgeräte darunter“, wie im Beispielschema):
//!
//! ```text
//!   Schrank oben (Schütz, Relais, SPS-Kanal)
//!   ── Klemmenlinie  y = K ───────────  Klemmen, eine je Ader, 20 pt Abstand, Quadrate berühren sich
//!   ── Kabel         y = K − 40 ──────  Kabel mit Adern an derselben x-Lage wie die Klemmen
//!   ── Feldgerät     y = K − 60 ──────  Anschlüsse des Geräts (obere Reihe), Kasten darunter
//! ```
//!
//! Im Beispielschema (Blatt 11) liegen Klemmen bei 454, Kabel bei 414 und der Motor bei 394: dieselben
//! Abstände. Die Klemmenlinie ist je Blatt frei, die Abstände darunter sind der Standard
//! ([`Bands`], im Firmenstandard einstellbar).

use crate::geom::P;
use kxmodel::Role;
use msformat::doc::Doc;
use msformat::library::SymbolFile;
use msformat::session::Session;
use serde::{Deserialize, Serialize};

/// Abstand Klemmenlinie → Kabel.
pub const CABLE_DY: f64 = 40.0;
/// Abstand Klemmenlinie → Anschlüsse des Feldgeräts.
pub const DEVICE_DY: f64 = 60.0;
/// Leitungsstück über den Klemmen (damit man oben anschliessen kann).
pub const STUB: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bands {
    pub cable: f64,
    pub device: f64,
}

impl Default for Bands {
    fn default() -> Self {
        Bands { cable: CABLE_DY, device: DEVICE_DY }
    }
}

/// Was ein Feldabgang zeichnet (ohne Symbole aus der Bibliothek).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Klemmenlinie
    pub k: f64,
    /// x-Lagen der Adern, aufsteigend
    pub xs: Vec<f64>,
    /// Klemmen, von links nach rechts
    pub terms: Vec<P>,
    /// Kabeladern: die erste trägt das Kabel, die übrigen sind Teilsymbole
    pub cores: Vec<P>,
    /// Einfügepunkt des Feldgeräts
    pub device: P,
    /// senkrechte Leitungen von über den Klemmen bis zu den Geräteanschlüssen
    pub wires: Vec<(P, P)>,
}

/// Plan für ein Feldgerät mit den Anschlüssen `pins` (relativ zum Einfügepunkt), erster Anschluss
/// bei x = `at_x`, Klemmenlinie bei `k`. Nur Geräte mit allen Anschlüssen in einer Reihe oben.
pub fn plan(pins: &[(String, P)], at_x: f64, k: f64, b: &Bands) -> Result<Plan, String> {
    if pins.len() < 2 {
        return Err("Das Gerät hat weniger als zwei Anschlüsse.".into());
    }
    let y0 = pins[0].1[1];
    if pins.iter().any(|p| (p.1[1] - y0).abs() > 0.01) {
        return Err("Die Anschlüsse des Geräts liegen nicht in einer Reihe (z.B. Anschlüsse oben und unten).".into());
    }
    let mut xs: Vec<f64> = pins.iter().map(|p| at_x + p.1[0]).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let device = [at_x, k - b.device - y0];
    let ytop = k + STUB;
    Ok(Plan { k, terms: xs.iter().map(|x| [*x, k]).collect(), cores: xs.iter().map(|x| [*x, k - b.cable]).collect(), wires: xs.iter().map(|x| ([*x, ytop], [*x, k - b.device])).collect(), device, xs })
}

// ------------------------------------------------------------------------------ Symbole und Setzen

/// Eigene Firmenbibliotheken («Firma …», z. B. Firma Elektro): ihre Klemmen, Kabel und Geräte gleichen Namens gehen vor.
fn is_company(p: &std::path::Path) -> bool {
    crate::symlibs::key_of(p).starts_with("firma")
}

/// Feldgeräte der Bibliotheken: Gerät (Art `MGer_M/B/Y`), mindestens zwei Anschlüsse, alle in einer Reihe.
/// Nach Namen sortiert; gibt es einen Namen in mehreren Bibliotheken, gilt der der Firmenbibliothek.
pub fn field_devices(index: &[crate::agent_tools::SymInfo]) -> Vec<&crate::agent_tools::SymInfo> {
    let ok = |s: &&crate::agent_tools::SymInfo| {
        let k = s.kind.trim();
        // M Motoren, B Fühler und Schalter, Y Ventile und Antriebe; von R nur die Messwiderstände (Fühler PT100, NTC), keine Widerstände
        let rtd = k.starts_with("MGer_R") && s.name.to_lowercase().contains("fühler");
        s.device && (k.starts_with("MGer_M") || k.starts_with("MGer_B") || k.starts_with("MGer_Y") || rtd) && s.pins.len() >= 2 && s.pins.iter().all(|p| (p.1[1] - s.pins[0].1[1]).abs() < 0.01)
    };
    let mut v: Vec<&crate::agent_tools::SymInfo> = index.iter().filter(ok).collect();
    // nach Namen, bei gleichem Namen das eigene zuerst (das Entdoppeln behält das erste)
    v.sort_by(|a, b| a.name.cmp(&b.name).then(is_company(&b.path).cmp(&is_company(&a.path))));
    v.dedup_by(|a, b| a.name == b.name);
    v
}

/// Die Rollen, die ein Wort für ein Feldgerät meinen kann, als Kennbuchstabe der Art (`MGer_Y`: Ventile und Antriebe,
/// `MGer_M`: Motoren, `MGer_R`/`MGer_B`: Fühler, `MGer_B`: Schalter und Wächter). Ventil vor Motor, weil
/// „Stellantrieb“ ein Ventil meint.
const ROLE_WORDS: [(&[&str], &[char]); 4] = [
    (&["ventil", "klappe", "antrieb", "stellglied", "schieber", "magnet"], &['Y']),
    (&["pumpe", "motor", "ventilator", "lüfter", "luefter", "gebläse", "geblaese", "verdichter"], &['M']),
    (&["fühler", "fuehler", "sensor", "temperatur", "feuchte", "pt100", "ni1000", "ntc"], &['R', 'B']),
    (&["thermostat", "pressostat", "wächter", "waechter", "schalter", "melder", "schwimmer"], &['B']),
];

/// Feldgerät zu einem Wunsch, wenn der Name nicht passt: nach der Rolle, die das Wort meint („Stellventil“ → das Ventil
/// der Bibliothek, „Umwälzpumpe“ → ein Motor). Unter den Geräten der Rolle das mit den meisten gemeinsamen Wörtern, sonst
/// das erste. `devs`: Name und Art (`MGer_Y` …).
pub fn by_role<'a>(devs: &[(&'a str, &str)], want: &str) -> Option<&'a str> {
    let w = want.to_lowercase();
    let letters = ROLE_WORDS.iter().find(|(words, _)| words.iter().any(|x| w.contains(x))).map(|(_, l)| *l)?;
    let letter = |kind: &str| kind.trim().strip_prefix("MGer_").and_then(|r| r.chars().next());
    let words: Vec<&str> = w.split(|c: char| !c.is_alphanumeric()).filter(|x| x.chars().count() >= 3).collect();
    let shared = |name: &str| {
        let n = name.to_lowercase();
        words.iter().filter(|x| n.contains(**x)).count() + n.split(|c: char| !c.is_alphanumeric()).filter(|x| x.chars().count() >= 3 && w.contains(x)).count()
    };
    // die Reihenfolge der Rollen zählt (PT100 vor allgemeinem Fühler), dann die gemeinsamen Wörter, dann der Name
    letters.iter().find_map(|l| {
        let mut of: Vec<&(&'a str, &str)> = devs.iter().filter(|(_, k)| letter(k) == Some(*l)).collect();
        of.sort_by_key(|(n, _)| std::cmp::Reverse(shared(n)));
        of.first().map(|(n, _)| *n)
    })
}

/// Dateien der Symbole eines Feldabgangs.
#[derive(Clone, Debug)]
pub struct FieldPaths {
    pub device: std::path::PathBuf,
    /// Name des Geräts in der Bibliothek
    pub name: String,
    /// Anschlüsse des Geräts relativ zum Einfügepunkt
    pub pins: Vec<(String, P)>,
    pub term_first: std::path::PathBuf,
    pub term_next: std::path::PathBuf,
    pub term_pe: Option<std::path::PathBuf>,
    pub term_n: Option<std::path::PathBuf>,
    pub cab_first: std::path::PathBuf,
    pub cab_next: std::path::PathBuf,
}

/// Sucht Gerät, Klemmen und Kabel in den Bibliotheken. Das Gerät nach Namen (Firmenbibliothek zuerst); Klemmen und
/// Kabeladern nach den Rollen des Firmenstandards (`chosen`, [`crate::roles`]), also dieselben wie beim
/// Klemmen-Werkzeug, auf Netzschienen und in Vorlagen.
pub fn resolve(index: &[crate::agent_tools::SymInfo], chosen: &std::collections::BTreeMap<String, String>, device: &str) -> Result<FieldPaths, String> {
    let mut devs = field_devices(index);
    // eigene Geräte zuerst (gleicher Name in mehreren Bibliotheken)
    devs.sort_by_key(|s| !is_company(&s.path));
    let want = device.trim().to_lowercase();
    let d = devs
        .iter()
        .find(|s| s.name.trim().to_lowercase() == want)
        .or_else(|| devs.iter().find(|s| s.name.to_lowercase().contains(&want)))
        .or_else(|| {
            let pairs: Vec<(&str, &str)> = devs.iter().map(|s| (s.name.as_str(), s.kind.as_str())).collect();
            by_role(&pairs, &want).and_then(|n| devs.iter().find(|s| s.name == n))
        })
        .ok_or_else(|| format!("Feldgerät '{device}' gibt es nicht. Verfügbar: {}", devs.iter().map(|s| s.name.trim()).collect::<Vec<_>>().join(", ")))?;
    let role = |key: &str| crate::roles::resolve(index, chosen, key);
    let tf = role("klemme.erste").ok_or("Kein Klemmensymbol (MKle_X) in der Bibliothek.")?;
    let tn = role("klemme.folgende").unwrap_or(tf);
    let cf = role("leiter.erste").ok_or("Kein Kabelsymbol (MKab_W) in der Bibliothek.")?;
    let cn = role("leiter.folgende").ok_or("Kein Kabelsymbol (mKab_W) in der Bibliothek.")?;
    Ok(FieldPaths {
        device: d.path.clone(),
        name: d.name.trim().to_string(),
        pins: d.pins.clone(),
        term_first: tf.path.clone(),
        term_next: tn.path.clone(),
        term_pe: role("klemme.pe").map(|s| s.path.clone()),
        term_n: role("klemme.n").map(|s| s.path.clone()),
        cab_first: cf.path.clone(),
        cab_next: cn.path.clone(),
    })
}

/// Die geladenen Symbole eines Feldabgangs.
pub struct FieldSyms<'a> {
    pub device: &'a SymbolFile,
    pub term_first: &'a SymbolFile,
    pub term_next: &'a SymbolFile,
    pub term_pe: Option<&'a SymbolFile>,
    pub term_n: Option<&'a SymbolFile>,
    pub cab_first: &'a SymbolFile,
    pub cab_next: &'a SymbolFile,
}

/// Was gesetzt wurde.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    /// Objekte des Abgangs auf dem Blatt, in Zeichenreihenfolge
    pub objects: Vec<kxmodel::ElementId>,
    pub device_tag: String,
    pub cable_tag: String,
    /// Klemmenleiste und Nummern der Klemmen, von links nach rechts
    pub strip_tag: String,
    pub terminals: Vec<String>,
}

/// Das eben gesetzte Gerät (Objekte `r`) aus dem Modell des Blatts.
fn placed(doc: &Doc, r: &[kxmodel::ElementId]) -> Option<kxmodel::Placement> {
    let m = msformat::model::sheet(doc);
    m.devices.iter().find(|d| r.first() == Some(&d.id)).cloned()
}

fn tag_in(doc: &Doc, r: &[kxmodel::ElementId]) -> String {
    placed(doc, r).map(|d| d.tag()).unwrap_or_default()
}

fn pin_in(doc: &Doc, r: &[kxmodel::ElementId]) -> String {
    placed(doc, r).and_then(|d| d.pins.first().map(|p| p.name.clone())).unwrap_or_default()
}

/// Setzt ein Kabel mit einer Ader je Punkt in `cores` (die erste `first` trägt das Kabel, die übrigen sind Teilsymbole
/// `next`) und nummeriert die Adern 1…n. Gibt die Objekte der ersten Ader zurück. Für Feldabgang und Pakete.
pub fn place_cable(s: &mut Session, page: i64, cores: &[P], first: &SymbolFile, next: &SymbolFile) -> Option<Vec<kxmodel::ElementId>> {
    let mut master = None;
    for (n, at) in cores.iter().enumerate() {
        let r = s.place_symbol(page, if n == 0 { first } else { next }, *at, None);
        if n == 0 {
            master = r;
        }
    }
    let ken = master.clone().and_then(|r| {
        let d = s.doc(page)?;
        let sym_id = placed(d, &r)?.placement?;
        s.devices().placement(sym_id)?.device
    });
    if let Some(k) = ken {
        let _ = s.number_terminals("Kab_W", Some(k), 1, false, "");
    }
    master
}

/// Zeichnet den Abgang nach `pl`: Leitungen, Gerät, Kabel (Adern 1…n nummeriert), zuletzt die Klemmen auf
/// die Leitungen (sie setzen die Leiste des Blatts fort, die erste beginnt einen Abschnitt mit dem
/// Leistenkennzeichen des Blatts). `names`: Anschlussname je Ader, PE und N bekommen eigene Klemmen. `new_strip`: der Abgang
/// beginnt eine eigene Leiste mit Klemme 1 (Kennzeichnung nach Pfad: eine Leiste je Pfad wie `-260X1` im Referenzprojekt).
pub fn place(s: &mut Session, page: i64, pl: &Plan, names: &[String], y: &FieldSyms, auto_dots: bool, new_strip: bool) -> Placed {
    let from = s.next_id(page);
    let mut new = Vec::new();
    for (a, b) in &pl.wires {
        new.extend(s.add_line(page, *a, *b, &msformat::session::default_line_style()));
    }
    if auto_dots {
        s.auto_junctions(page, &new);
    }
    let dev_range = s.place_symbol(page, y.device, pl.device, None);
    let master = place_cable(s, page, &pl.cores, y.cab_first, y.cab_next);
    let mut out = Placed::default();
    for (n, at) in pl.terms.iter().enumerate() {
        let (left, strip_tag) = if new_strip { (false, None) } else { s.doc(page).map(|d| crate::kits::strip_context(d, *at)).unwrap_or((false, None)) };
        let follow = left || n > 0;
        let cond = names.get(n).map(|x| x.as_str()).unwrap_or("");
        let (sym, bmk) = if follow {
            let special = match cond {
                "PE" => y.term_pe,
                "N" => y.term_n,
                _ => None,
            };
            (special.unwrap_or(y.term_next), None)
        } else {
            (y.term_first, strip_tag)
        };
        if let Some(r) = s.place_symbol(page, sym, *at, bmk.as_deref()) {
            if let Some(d) = s.doc(page) {
                if out.strip_tag.is_empty() {
                    out.strip_tag = tag_in(d, &r);
                }
                out.terminals.push(pin_in(d, &r));
            }
        }
    }
    out.objects = s.added_since(page, from);
    if let Some(d) = s.doc(page) {
        if let Some(r) = &dev_range {
            out.device_tag = tag_in(d, r);
        }
        if let Some(r) = &master {
            out.cable_tag = tag_in(d, r);
        }
    }
    out
}

/// Klemmenreihen eines Blatts: Höhe und x-Lagen der Klemmen (Symbolart `…Kle_X`), von oben nach unten.
pub fn terminal_rows(doc: &Doc) -> Vec<(f64, Vec<f64>)> {
    msformat::model::sheet(doc).terminal_rows()
}

/// Klemmenlinie und Bänder eines Blatts, wie sie gezeichnet sind: die Klemmenreihe mit den meisten Klemmen; darunter je
/// Klemme das Kabel (Ader an derselben x-Lage) und das Feldgerät (Anschluss an derselben x-Lage). `None`: keine Klemmen.
pub fn layout_of(doc: &Doc) -> Option<(f64, Option<Bands>)> {
    let rows = terminal_rows(doc);
    let (k, xs) = rows.iter().max_by(|a, b| a.1.len().cmp(&b.1.len()).then(b.0.total_cmp(&a.0)))?.clone();
    // Einfügepunkte der Geräte
    let m = msformat::model::sheet(doc);
    let mut cab: Vec<f64> = Vec::new();
    let mut dev: Vec<f64> = Vec::new();
    for x in &xs {
        let below = |want: &dyn Fn(&kxmodel::Placement) -> bool| {
            m.devices.iter().filter(|d| want(d) && (d.at[0] - x).abs() < 0.5 && d.at[1] < k - 0.5 && d.at[1] > k - 400.0).map(|d| k - d.at[1]).fold(f64::MAX, f64::min)
        };
        let c = below(&|d| d.class == kxmodel::Class::Cable);
        // Feldgerät: Gerät (ausser Schutz) oder Schaltgerät als Hauptsymbol, oder ein Kasten als Darstellung
        let d = below(&|d| {
            use kxmodel::Class;
            (d.role == Role::Main && matches!(d.class, Class::Field(_) | Class::Equipment | Class::Coil | Class::Switch)) || (d.role == Role::Linked && d.class == Class::Equipment)
        });
        if c < f64::MAX {
            cab.push(c);
        }
        if d < f64::MAX && (c == f64::MAX || d > c) {
            dev.push(d);
        }
    }
    let most = |v: &mut Vec<f64>| -> Option<f64> {
        if v.is_empty() {
            return None;
        }
        v.sort_by(f64::total_cmp);
        let mut best = (v[0], 0);
        for x in v.iter() {
            let n = v.iter().filter(|y| (*y - x).abs() < 0.5).count();
            if n > best.1 {
                best = (*x, n);
            }
        }
        Some(best.0)
    };
    let bands = match (most(&mut cab), most(&mut dev)) {
        (Some(c), Some(d)) if d > c => Some(Bands { cable: c, device: d }),
        _ => None,
    };
    Some((k, bands))
}

/// Klemmenlinie und Bänder für neue Abgänge auf Blatt `page`: wie auf dem Blatt selbst, sonst wie auf den nächsten
/// Blättern (bis 8 daneben, die Bänder vom ersten, das welche zeigt). `None`: nirgends Klemmen.
pub fn page_layout(s: &mut Session, page: i64) -> Option<(f64, Option<Bands>)> {
    let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    nums.sort_by_key(|n| ((*n - page).abs(), *n > page));
    let mut line: Option<f64> = None;
    for n in nums.into_iter().take(9) {
        if s.ensure_loaded(n).is_err() {
            continue;
        }
        let Some((k, b)) = s.doc(n).and_then(layout_of) else { continue };
        let k = *line.get_or_insert(k);
        if b.is_some() {
            return Some((k, b));
        }
    }
    line.map(|k| (k, None))
}

/// Klemmenlinie für ein Blatt ohne Vorbild: ein Drittel über dem unteren Rand des Zeichenrahmens, darunter Platz für Kabel
/// und Feldgeräte (wie im Elektroschema üblich: Schrank oben, Feld unten).
pub fn default_line(doc: &Doc) -> f64 {
    let h = doc.header();
    let (f, z) = (h.frame, h.zero);
    let k = f[1] + (f[3] * 0.37).max(200.0);
    z[1] + ((k - z[1]) / 10.0).round() * 10.0
}

/// Klemmenlinie, an der ein neuer Abgang bei `near` ausgerichtet wird: die nächste Reihe auf dem Blatt
/// (höchstens 60 pt daneben), sonst die Höhe von `near`.
pub fn snap_line(doc: &Doc, near: P) -> f64 {
    terminal_rows(doc).into_iter().map(|r| r.0).filter(|y| (y - near[1]).abs() <= 60.0).min_by(|a, b| (a - near[1]).abs().total_cmp(&(b - near[1]).abs())).unwrap_or(near[1])
}

/// Ein Kabelband, das nicht stimmt.
#[derive(Clone, Debug, PartialEq)]
pub struct BandFinding {
    /// Symb-Objekte der Kabelteile (zum Auswählen)
    pub objs: Vec<kxmodel::ElementId>,
    pub at: P,
    pub text: String,
    /// Verschiebungen: (Gerät, Versatz)
    pub moves: Vec<(kxmodel::ElementId, P)>,
}

/// Mehradrige Kabel unter den Klemmen: Kabelteile (`…Kab_W`) einer Höhe, die im Abstand von höchstens
/// 20 pt nebeneinander stehen (mindestens drei, Kabel und Adern), gehören zu einem Abgang. Liegt ein
/// solches Kabel genau unter Klemmen (gleiche x-Lage, bis 120 pt darunter), soll es `b.cable` unter der
/// Klemmenlinie liegen. Einadrige Kabel im Steuerstromkreis (Klemme, Kabel, Klemme in Reihe) bleiben frei.
pub fn check_bands(doc: &Doc, b: &Bands) -> Vec<BandFinding> {
    let rows = terminal_rows(doc);
    // Kabelteile nach Höhe, dann nach x zu Gruppen zusammenhängender Teile
    let m = msformat::model::sheet(doc);
    let mut parts: Vec<(f64, f64, kxmodel::ElementId, kxmodel::ElementId)> = m.devices.iter().filter(|d| d.class == kxmodel::Class::Cable).map(|d| (d.at[1], d.at[0], d.id, d.symbol)).collect();
    parts.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    let mut clusters: Vec<Vec<(f64, f64, kxmodel::ElementId, kxmodel::ElementId)>> = Vec::new();
    for p in parts {
        match clusters.last_mut() {
            Some(c) if (c[0].0 - p.0).abs() < 0.5 && p.1 - c.last().unwrap().1 <= 20.5 => c.push(p),
            _ => clusters.push(vec![p]),
        }
    }
    type RowCables = (f64, Vec<(kxmodel::ElementId, kxmodel::ElementId, f64)>);
    let mut by_row: Vec<RowCables> = Vec::new();
    for c in clusters.into_iter().filter(|c| c.len() >= 3) {
        let cy = c[0].0;
        // die nächste Klemmenreihe darüber, die an den x-Lagen des Kabels Klemmen hat
        let row = rows.iter().filter(|r| r.0 > cy && r.0 - cy <= 120.0 && c.iter().all(|p| r.1.iter().any(|x| (x - p.1).abs() < 0.5))).min_by(|x, y| (x.0 - cy).total_cmp(&(y.0 - cy)));
        let Some(row) = row else { continue };
        if (cy - (row.0 - b.cable)).abs() > 0.5 {
            for p in c {
                match by_row.iter_mut().find(|r| r.0 == row.0) {
                    Some(r) => r.1.push((p.2, p.3, p.0)),
                    None => by_row.push((row.0, vec![(p.2, p.3, p.0)])),
                }
            }
        }
    }
    by_row
        .into_iter()
        .map(|(k, parts)| {
            let want = k - b.cable;
            let have: Vec<String> = {
                let mut v: Vec<String> = parts.iter().map(|p| msformat::num::fmt_num(k - p.2)).collect();
                v.dedup();
                v
            };
            let first = parts[0].1;
            let at = m.devices.iter().find(|d| d.symbol == first).map(|d| d.at).unwrap_or([0.0, want]);
            BandFinding {
                objs: parts.iter().map(|p| p.1).collect(),
                at,
                text: format!("Kabel unter der Klemmenlinie: {} pt statt {} pt ({} Teile)", have.join("/"), msformat::num::fmt_num(b.cable), parts.len()),
                moves: parts.iter().map(|p| (p.0, [0.0, want - p.2])).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;
    use msformat::session::Session;

    fn pins(v: &[(&str, f64, f64)]) -> Vec<(String, P)> {
        v.iter().map(|(n, x, y)| (n.to_string(), [*x, *y])).collect()
    }

    #[test]
    fn a_motor_feeder_hangs_in_the_bands() {
        // Drehstrommotor: U1 V1 W1 PE bei -20 0 20 40, erster Anschluss soll bei x = 320 liegen → Gerät bei x = 340
        let p = pins(&[("U1", -20.0, 0.0), ("V1", 0.0, 0.0), ("W1", 20.0, 0.0), ("PE", 40.0, 0.0)]);
        let pl = plan(&p, 340.0, 454.0, &Bands::default()).unwrap();
        assert_eq!(pl.xs, vec![320.0, 340.0, 360.0, 380.0]);
        assert_eq!(pl.terms[0], [320.0, 454.0]);
        assert_eq!(pl.cores[0], [320.0, 414.0]);
        assert_eq!(pl.device, [340.0, 394.0]);
        assert_eq!(pl.wires[3], ([380.0, 474.0], [380.0, 394.0]));
        // zwei Reihen werden abgelehnt
        let two = pins(&[("Y1", 0.0, 0.0), ("Y2", 80.0, 0.0), ("N", 40.0, -40.0)]);
        assert!(plan(&two, 100.0, 400.0, &Bands::default()).unwrap_err().contains("nicht in einer Reihe"));
        assert!(plan(&p[..1], 0.0, 0.0, &Bands::default()).is_err());
    }

    #[test]
    fn the_sample_sheet_already_follows_the_bands() {
        let (_b, dir) = testutil::setup("feldabgang");
        let mut s = Session::open(&dir).unwrap();
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).unwrap();
        }
        let rows = terminal_rows(s.doc(11).unwrap());
        assert_eq!(rows[0].0, 454.0, "Klemmen von Blatt 11");
        for (n, _) in s.page_list() {
            let f = check_bands(s.doc(n).unwrap(), &Bands::default());
            assert!(f.is_empty(), "Blatt {n}: {f:#?}");
        }
        // die Reihe bei 454 hat zwei Gruppen mit 4 Klemmen: eine neue Klemmenlinie bei 440 rastet dort ein
        assert_eq!(snap_line(s.doc(11).unwrap(), [500.0, 440.0]), 454.0);
        assert_eq!(snap_line(s.doc(11).unwrap(), [500.0, 540.0]), 540.0, "weiter als 60 pt: keine Reihe in der Nähe");
    }

    #[test]
    fn a_cable_off_its_band_is_found_and_moved_back() {
        let (_b, dir) = testutil::setup("feldabgang-fix");
        let mut s = Session::open(&dir).unwrap();
        s.ensure_loaded(11).unwrap();
        // das Kabel -W2 (Teile bei x 320 … 380, y 414) um 10 pt nach unten schieben
        let m = msformat::model::sheet(s.doc(11).unwrap());
        let devs: Vec<_> = m.of_class(kxmodel::Class::Cable).filter(|d| d.at[0] < 400.0).collect();
        assert_eq!(devs.len(), 4, "Kabel und drei Adern");
        for d in devs {
            s.move_with_wires(11, &d.members, [0.0, -10.0], &|p, q, _| vec![p, q], false);
        }
        let f = check_bands(s.doc(11).unwrap(), &Bands::default());
        assert_eq!(f.len(), 1, "{f:#?}");
        assert!(f[0].text.contains("50 pt statt 40 pt"), "{}", f[0].text);
        let fixes = crate::standard::StdFix::Moves { page: 11, moves: f[0].moves.clone() };
        crate::standard::apply_fixes(&mut s, &[fixes], &|p, q, _| vec![p, q], false).unwrap();
        assert!(check_bands(s.doc(11).unwrap(), &Bands::default()).is_empty());
    }

    #[test]
    fn a_device_is_found_by_its_role() {
        let devs = [("Drehstrommotor", "MGer_M"), ("Fühler", "MGer_B"), ("Fühler PT100", "MGer_R"), ("Magnetventil ext.", "MGer_Y"), ("Thermostat extern", "MGer_B")];
        assert_eq!(by_role(&devs, "Stellventil"), Some("Magnetventil ext."));
        assert_eq!(by_role(&devs, "Stellantrieb 0-10 V"), Some("Magnetventil ext."), "Antrieb ist ein Ventil, kein Motor");
        assert_eq!(by_role(&devs, "Umwälzpumpe"), Some("Drehstrommotor"));
        assert_eq!(by_role(&devs, "Vorlauftemperatur PT100"), Some("Fühler PT100"), "Messwiderstand vor allgemeinem Fühler");
        assert_eq!(by_role(&devs, "Frostschutzthermostat"), Some("Thermostat extern"));
        assert_eq!(by_role(&devs, "Kaffeemaschine"), None);
        assert_eq!(by_role(&[("Drehstrommotor", "MGer_M")], "Stellventil"), None, "ohne Ventil in der Bibliothek kein Ersatz");
    }
}
