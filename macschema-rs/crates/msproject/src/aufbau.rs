//! Blattaufbau: auf welcher Höhe welche Geräteart im Stromlaufplan liegt.
//!
//! Ein sauberes Schema hat auf jedem Blatt denselben Aufbau von oben nach unten: Schienen, Schutz, SPS-Kanäle, Schütze,
//! Klemmenlinie, Kabel, Feldgeräte. Niemand setzt einen Motor in die Blattmitte. Dieser Aufbau wird hier
//!
//! - aus den Blättern eines Projekts **abgelesen** ([`learn`]: je Art die Höhe, die auf den meisten Blättern vorkommt),
//! - für ein Blatt in absolute Höhen **umgerechnet** ([`Aufbau::y`], [`Aufbau::for_page`]),
//! - den Agenten als Text **mitgegeben** ([`Aufbau::brief`], [`page_state`]), bevor sie den ersten Strich zeichnen,
//! - und von den Zeichenwerkzeugen **eingehalten** ([`Aufbau::place_y`]): ein Symbol landet auf der Höhe seiner Art,
//!   egal welche Höhe das Modell nennt.
//!
//! Höhen sind Abstände vom unteren Rand des Zeichenrahmens (Einfügepunkt der Symbole), damit sie für jedes Blatt mit
//! demselben Formular gelten.

use msformat::doc::{Doc, PageHeader};
use msformat::session::Session;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Geräteart mit fester Höhe im Blatt, von oben nach unten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    Rails,
    Protect,
    Plc,
    Switch,
    Terminals,
    Cable,
    Field,
}

impl Band {
    pub const ALL: [Band; 7] = [Band::Rails, Band::Protect, Band::Plc, Band::Switch, Band::Terminals, Band::Cable, Band::Field];

    /// Name für Meldungen an Nutzer und Modell.
    pub fn name(self) -> &'static str {
        match self {
            Band::Rails => "Schienen",
            Band::Protect => "Schutz",
            Band::Plc => "SPS-Kanäle",
            Band::Switch => "Schütze und Relais",
            Band::Terminals => "Klemmen",
            Band::Cable => "Kabel",
            Band::Field => "Feldgeräte",
        }
    }

    /// Schlüssel in gespeicherten Daten (`Aufbau::learned`).
    pub fn key(self) -> &'static str {
        match self {
            Band::Rails => "rails",
            Band::Protect => "protect",
            Band::Plc => "plc",
            Band::Switch => "switch",
            Band::Terminals => "terminals",
            Band::Cable => "cable",
            Band::Field => "field",
        }
    }

    /// Band einer Symbolart (`kind` des Symbols, z. B. `MGer_M`); `None`: die Art hat keine feste Höhe (Kontakte,
    /// Kästen, Verweise).
    pub fn of_kind(kind: &str) -> Option<Band> {
        let k = kind.trim();
        if k.ends_with("Kle_X") {
            return Some(Band::Terminals);
        }
        if k.contains("Kab_W") {
            return Some(Band::Cable);
        }
        if k.starts_with("LAbb_inp") || k.starts_with("LAbb_out") {
            return Some(Band::Plc);
        }
        // Hauptsymbol `M…`, Teilsymbol `m…`
        let rest = k.strip_prefix('M').or_else(|| k.strip_prefix('m'))?;
        match rest {
            "Ger_F" | "Kon_Q" | "Kon_F" => Some(Band::Protect),
            "Kon_K" => Some(Band::Switch),
            "Ger_M" | "Ger_B" | "Ger_Y" | "Ger_E" | "Ger_R" => Some(Band::Field),
            _ => None,
        }
    }
}

/// Der Aufbau: Höhe je Band über dem unteren Rand des Zeichenrahmens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aufbau {
    /// oberste Schiene (L1); die weiteren je [`crate::kits::RAIL_STEP`] tiefer
    pub rails: f64,
    pub protect: f64,
    pub plc: f64,
    pub switch: f64,
    pub terminals: f64,
    pub cable: f64,
    pub field: f64,
    /// Höhe des Zeichenrahmens, für den die Höhen gelten (anderes Formular: im Verhältnis)
    pub frame_height: f64,
    /// aus wie vielen Blättern abgelesen (0 = Vorgabe)
    pub sheets: usize,
    /// Bänder, die abgelesen sind ([`Band::key`]); die übrigen sind Vorgabe
    pub learned: Vec<String>,
}

impl Default for Aufbau {
    fn default() -> Self {
        Aufbau::default_for(1108.0)
    }
}

fn r10(v: f64) -> f64 {
    (v / 10.0).round() * 10.0
}

impl Aufbau {
    /// Vorgabe für ein Blatt ohne Vorbild: Schrank oben, Klemmenlinie ein gutes Drittel über dem unteren Rand, Feld
    /// darunter (dieselben Werte wie `kits::rail_geometry` und `feldabgang::default_line`).
    pub fn default_for(frame_height: f64) -> Aufbau {
        let fh = if frame_height > 200.0 { frame_height } else { 1108.0 };
        let rails = fh - 94.0;
        let protect = rails - 4.0 * crate::kits::RAIL_STEP - 60.0;
        let terminals = r10((fh * 0.37).max(200.0));
        Aufbau {
            rails,
            protect,
            plc: protect - 100.0,
            switch: r10(terminals + (protect - terminals) / 3.0),
            terminals,
            cable: terminals - crate::feldabgang::CABLE_DY,
            field: terminals - crate::feldabgang::DEVICE_DY,
            frame_height: fh,
            sheets: 0,
            learned: Vec::new(),
        }
    }

    pub fn get(&self, b: Band) -> f64 {
        match b {
            Band::Rails => self.rails,
            Band::Protect => self.protect,
            Band::Plc => self.plc,
            Band::Switch => self.switch,
            Band::Terminals => self.terminals,
            Band::Cable => self.cable,
            Band::Field => self.field,
        }
    }

    fn set(&mut self, b: Band, v: f64) {
        match b {
            Band::Rails => self.rails = v,
            Band::Protect => self.protect = v,
            Band::Plc => self.plc = v,
            Band::Switch => self.switch = v,
            Band::Terminals => self.terminals = v,
            Band::Cable => self.cable = v,
            Band::Field => self.field = v,
        }
    }

    pub fn is_learned(&self, b: Band) -> bool {
        self.learned.iter().any(|k| k == b.key())
    }

    /// Absolute Höhe des Bands auf einem Blatt mit Kopf `h`, im Raster des Blatts (10 pt ab Nullpunkt).
    pub fn y(&self, h: &PageHeader, b: Band) -> f64 {
        let fh = h.frame[3];
        let scale = if fh > 200.0 && self.frame_height > 200.0 && (fh - self.frame_height).abs() > 1.0 { fh / self.frame_height } else { 1.0 };
        let y = h.frame[1] + self.get(b) * scale;
        h.zero[1] + ((y - h.zero[1]) / 10.0).round() * 10.0
    }

    /// Abstände für den Feldabgang: Kabel und Gerät unter der Klemmenlinie.
    pub fn bands(&self) -> crate::feldabgang::Bands {
        let (c, d) = (self.terminals - self.cable, self.terminals - self.field);
        if c > 0.0 && d > c {
            crate::feldabgang::Bands { cable: c, device: d }
        } else {
            Default::default()
        }
    }

    /// Abstände für einen Feldabgang auf Blatt `h` mit der Klemmenlinie auf `k`: bis zur Kabel- und zur Gerätehöhe des
    /// Blatts (aus den gerasterten Höhen, damit zweimal Rechnen dasselbe ergibt).
    pub fn bands_at(&self, h: &PageHeader, k: f64) -> crate::feldabgang::Bands {
        let (c, d) = (k - self.y(h, Band::Cable), k - self.y(h, Band::Field));
        if c > 0.0 && d > c {
            crate::feldabgang::Bands { cable: c, device: d }
        } else {
            self.bands()
        }
    }

    /// Der Aufbau für ein bestimmtes Blatt: Hat das Blatt selbst schon mindestens zwei Symbole eines Bands auf einer
    /// Höhe, gilt diese (Neues reiht sich ein); sonst der Aufbau des Projekts.
    pub fn for_page(&self, doc: &Doc) -> Aufbau {
        let h = doc.header();
        let mut out = self.clone();
        if h.frame[3] <= 200.0 {
            return out;
        }
        // Höhen dieses Aufbaus auf das Formular des Blatts umrechnen
        if (h.frame[3] - out.frame_height).abs() > 1.0 {
            for b in Band::ALL {
                out.set(b, self.y(&h, b) - h.frame[1]);
            }
            out.frame_height = h.frame[3];
        }
        // Eigene Höhen des Blatts: Ist eine Höhe im Projekt einheitlich (abgelesen), gilt die des Blatts nur als Spielart
        // (bis 60 pt daneben), damit ein verzeichnetes Blatt nicht zum Vorbild für Neues wird. Ist sie es nicht (Vorgabe,
        // uneinheitliches Projekt), gilt die Reihe des Blatts selbst: Neues reiht sich neben das Vorhandene.
        let own = sample(doc, &h);
        let mut from_sheet: Vec<Band> = Vec::new();
        for b in Band::ALL {
            if let Some((v, n)) = mode(own.iter().filter(|s| s.0 == b).map(|s| s.1)) {
                let take = if self.is_learned(b) { (n >= 2 || b == Band::Rails) && (v - out.get(b)).abs() <= 60.0 } else { true };
                if take {
                    out.set(b, v);
                    from_sheet.push(b);
                }
            }
        }
        // Kabel und Feldgeräte hängen an der Klemmenlinie: kommt sie vom Blatt, folgen sie ihr in den Abständen des Aufbaus
        if from_sheet.contains(&Band::Terminals) {
            for b in [Band::Cable, Band::Field] {
                if !from_sheet.contains(&b) {
                    out.set(b, out.terminals - (self.terminals - self.get(b)));
                }
            }
        }
        out
    }

    /// Höhe, auf die ein Symbol der Art `kind` auf diesem Blatt gehört, wenn das Modell `y` nennt. Klemmen bleiben auf
    /// einer vorhandenen Reihe in der Nähe von `y` (bewusste zweite Reihe). `None`: die Art hat keine feste Höhe.
    pub fn place_y(&self, doc: &Doc, kind: &str, y: f64) -> Option<(f64, Band)> {
        let b = Band::of_kind(kind)?;
        if b == Band::Rails {
            return None;
        }
        let h = doc.header();
        if h.frame[3] <= 200.0 {
            return None;
        }
        let mut want = self.for_page(doc).y(&h, b);
        if b == Band::Terminals {
            let near = crate::feldabgang::terminal_rows(doc).into_iter().map(|r| r.0).filter(|r| (r - y).abs() <= 30.0).min_by(|a, c| (a - y).abs().total_cmp(&(c - y).abs()));
            if let Some(r) = near {
                want = r;
            }
        }
        Some((want, b))
    }

    /// Woher der Aufbau stammt, als Satzteil.
    pub fn source(&self) -> String {
        match self.sheets {
            0 => "Vorgabe, das Projekt hat noch keine Stromlaufblätter".into(),
            // die Blätter stimmen nicht überein: ehrlich sagen, dass die Höhen nicht von ihnen stammen
            _ if !self.is_learned(Band::Terminals) => "Vorgabe, die Stromlaufblätter dieses Projekts sind nicht einheitlich aufgebaut".into(),
            n => format!("abgelesen aus {n} Stromlaufblättern dieses Projekts"),
        }
    }

    /// Der Aufbau als Auftragstext für die Agenten, mit absoluten Höhen für ein Blatt mit Kopf `h`.
    pub fn brief(&self, h: &PageHeader) -> String {
        let n = |v: f64| if (v - v.round()).abs() < 0.05 { format!("{}", v.round() as i64) } else { format!("{v:.1}") };
        let y = |b: Band| n(self.y(h, b));
        let f = h.frame;
        let (pw, first) = (h.path_width(), h.first_path());
        let last = first + (((f[0] + f[2] - h.zero[0]) / pw).floor() as i64 - 1).max(0);
        // einheitlich abgelesen: gilt überall; Vorgabe: gilt für neue Blätter, bestehende behalten ihre Reihen
        let scope = if self.is_learned(Band::Terminals) {
            "Er gilt für jedes Stromlaufblatt und ist verbindlich."
        } else {
            "Er gilt für neue Blätter. Auf bestehenden Blättern setzen die Werkzeuge Neues auf die Höhen, die das Blatt schon hat; der Stand des Blatts im [Kontext] nennt sie. Das ist kein Widerspruch."
        };
        format!(
            "Blattaufbau ({src}). {scope} Jede Geräteart hat ihre feste Höhe (y des Einfügepunkts), von oben nach unten:\n\
- Schienen (L1 L2 L3 N PE): die oberste auf y {rails}, jede weitere 20 tiefer\n\
- Schutz (Sicherung, Leitungsschutz, Motorschutz): y {protect}\n\
- SPS-Kanäle (Ein- und Ausgänge): y {plc}\n\
- Schütze und Relais: y {switch}\n\
- Klemmen: y {terminals}, alle Klemmen des Blatts auf dieser einen Linie\n\
- Kabel: y {cable}\n\
- Feldgeräte (Motor, Pumpe, Ventilator, Fühler, Ventil, Stellantrieb, Heizung): y {field}\n\
Schrank oben, Feld unten: Was ausserhalb des Schranks steht, liegt unter der Klemmenlinie und hängt über Klemme und Kabel am Schrank. Kein Gerät steht frei in der Blattmitte. Ein Stromkreis läuft senkrecht in seinem Pfad von der Schiene nach unten bis zum Feldgerät; Stromkreise stehen nebeneinander, nicht untereinander.\n\
Pfade {first} bis {last}, je {pw} breit: {path_x}. Zeichenrahmen x {fx0} bis {fx1}, y {fy0} bis {fy1}. Raster 10 ab Nullpunkt ({zx}, {zy}).\n\
Die Zeichenwerkzeuge setzen Symbole dieser Arten selbst auf ihre Höhe: Du wählst den Pfad (x), die Höhe ergibt sich.",
            src = self.source(),
            rails = y(Band::Rails),
            protect = y(Band::Protect),
            plc = y(Band::Plc),
            switch = y(Band::Switch),
            terminals = y(Band::Terminals),
            cable = y(Band::Cable),
            field = y(Band::Field),
            pw = n(pw),
            path_x = if first == 0 { format!("Pfad n beginnt bei x {} + {} · n", n(h.zero[0]), n(pw)) } else { format!("Pfad n beginnt bei x {} + {} · (n − {first})", n(h.zero[0]), n(pw)) },
            fx0 = n(f[0]),
            fx1 = n(f[0] + f[2]),
            fy0 = n(f[1]),
            fy1 = n(f[1] + f[3]),
            zx = n(h.zero[0]),
            zy = n(h.zero[1]),
        )
    }
}

/// Häufigster Wert (auf 0,5 pt) und wie oft er vorkommt; bei Gleichstand der grössere.
fn mode(vals: impl Iterator<Item = f64>) -> Option<(f64, usize)> {
    let mut m: BTreeMap<i64, usize> = BTreeMap::new();
    for v in vals {
        *m.entry((v * 2.0).round() as i64).or_default() += 1;
    }
    m.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0))).map(|(k, n)| (k as f64 / 2.0, n))
}

/// Was auf einem Blatt in welchem Band liegt: (Band, Höhe über dem unteren Rahmenrand). Die Schienen zählen einmal
/// (die oberste, nur Schienen über mindestens 40 % der Rahmenbreite).
fn sample(doc: &Doc, h: &PageHeader) -> Vec<(Band, f64)> {
    let mut out = Vec::new();
    let base = h.frame[1];
    for (a, b) in doc.groups() {
        let Some(sy) = (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb") else { continue };
        let Some(band) = Band::of_kind(&sy.raw_get("kind").unwrap_or_default()) else { continue };
        let Some(p) = sy.raw_nums("pt").filter(|v| v.len() >= 2) else { continue };
        // nur was im Zeichenrahmen liegt (Legenden und Abgelegtes daneben zählen nicht)
        if p[1] < base - 0.5 || p[1] > base + h.frame[3] + 0.5 {
            continue;
        }
        out.push((band, p[1] - base));
    }
    let wide = h.frame[2] * 0.4;
    let top = crate::kits::rails_of(doc).into_iter().filter(|r| r.x1 - r.x0 >= wide && matches!(r.name.as_str(), "L1" | "L2" | "L3" | "L" | "N" | "PE")).map(|r| r.y).fold(f64::MIN, f64::max);
    if top > f64::MIN {
        out.push((Band::Rails, top - base));
    }
    out
}

/// Liest den Aufbau aus Blättern ab: je Band stimmt jedes Blatt mit seiner häufigsten Höhe, die Höhe mit den meisten
/// Blättern gilt (ab zwei Blättern). Nur Blätter mit der Rahmenhöhe `frame_height` (`None`: die des ersten
/// Stromlaufblatts) und höchstens `max_sheets` Stromlaufblätter in der gegebenen Reihenfolge. Was sich nicht ablesen
/// lässt, bleibt Vorgabe.
pub fn learn_docs(docs: &[&Doc], frame_height: Option<f64>, max_sheets: usize) -> Aufbau {
    let mut fh = frame_height.filter(|h| *h > 200.0);
    let mut votes: BTreeMap<Band, Vec<f64>> = BTreeMap::new();
    let mut sheets = 0;
    for doc in docs {
        if sheets >= max_sheets {
            break;
        }
        let h = doc.header();
        if h.frame[3] <= 200.0 || fh.is_some_and(|f| (f - h.frame[3]).abs() > 1.0) {
            continue;
        }
        let found = sample(doc, &h);
        // ein Stromlaufblatt hat Klemmen, Schutz oder Feldgeräte
        if !found.iter().any(|s| matches!(s.0, Band::Terminals | Band::Protect | Band::Field)) {
            continue;
        }
        fh.get_or_insert(h.frame[3]);
        sheets += 1;
        for b in Band::ALL {
            if let Some((v, _)) = mode(found.iter().filter(|s| s.0 == b).map(|s| s.1)) {
                votes.entry(b).or_default().push(v);
            }
        }
    }
    let mut out = Aufbau::default_for(fh.unwrap_or(1108.0));
    out.sheets = sheets;
    for b in Band::ALL {
        let Some((v, n)) = votes.get(&b).and_then(|v| mode(v.iter().copied())) else { continue };
        if n >= 2 || sheets == 1 {
            out.set(b, v);
            out.learned.push(b.key().to_string());
        }
    }
    // Vorgaben, die nicht zwischen ihre abgelesenen Nachbarn passen, in die Mitte legen
    let between = |v: f64, lo: f64, hi: f64| v > lo && v < hi;
    if !out.is_learned(Band::Cable) && !between(out.cable, out.field, out.terminals) {
        out.cable = if out.is_learned(Band::Field) && out.field < out.terminals { r10((out.terminals + out.field) / 2.0) } else { out.terminals - crate::feldabgang::CABLE_DY };
    }
    if !out.is_learned(Band::Field) && out.field >= out.cable {
        out.field = out.cable - (crate::feldabgang::DEVICE_DY - crate::feldabgang::CABLE_DY);
    }
    if !out.is_learned(Band::Switch) && !between(out.switch, out.terminals, out.protect) {
        out.switch = r10(out.terminals + (out.protect - out.terminals) / 3.0);
    }
    if !out.is_learned(Band::Plc) && !between(out.plc, out.switch, out.protect) {
        out.plc = r10((out.switch + out.protect) / 2.0);
    }
    out
}

/// Liest den Aufbau aus dem Projekt ab: die Stromlaufblätter um Blatt `near` (die nächsten zuerst, höchstens 24, mit
/// demselben Formular wie `near`). Lädt dafür höchstens 90 Blätter.
pub fn learn(s: &mut Session, near: i64) -> Aufbau {
    let fh = s.ensure_loaded(near).ok().and_then(|_| s.doc(near)).map(|d| d.header().frame[3]).filter(|h| *h > 200.0);
    let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    nums.sort_by_key(|n| ((*n - near).abs(), *n > near));
    let mut have = Vec::new();
    let mut circuits = 0;
    for n in nums.into_iter().take(90) {
        if s.ensure_loaded(n).is_err() {
            continue;
        }
        let Some(doc) = s.doc(n) else { continue };
        have.push(n);
        let h = doc.header();
        if sample(doc, &h).iter().any(|x| matches!(x.0, Band::Terminals | Band::Protect | Band::Field)) {
            circuits += 1;
            if circuits >= 24 {
                break;
            }
        }
    }
    let docs: Vec<&Doc> = have.iter().filter_map(|n| s.doc(*n)).collect();
    learn_docs(&docs, fh, 24)
}

/// Ist das ein Stromlaufblatt (Klemmen, Schutz, Feldgeräte oder Schienen)?
pub fn is_circuit_sheet(doc: &Doc) -> bool {
    let h = doc.header();
    !sample(doc, &h).is_empty()
}

/// Vorbild für ein neues Stromlaufblatt: `page` selbst, wenn es eines ist, sonst das nächste Stromlaufblatt (höchstens
/// 60 Blätter weit geschaut). So bekommt ein neues Blatt nie das Formular des Deckblatts, nur weil der Nutzer gerade
/// dort steht.
pub fn model_sheet(s: &mut Session, page: i64) -> i64 {
    let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    nums.sort_by_key(|n| ((*n - page).abs(), *n < page));
    for n in nums.into_iter().take(60) {
        if s.ensure_loaded(n).is_ok() && s.doc(n).is_some_and(is_circuit_sheet) {
            return n;
        }
    }
    page
}

/// Nummer für ein neues Blatt mit Titel `title`, wenn keine genannt ist: Beginnt der Titel mit einem Anlagenkürzel, das es
/// gibt (`H12 …`), kommt das Blatt hinter die Blätter dieser Anlage; ist das Kürzel neu (`H13 …`), in den nächsten freien
/// Zehnerblock nach der letzten Anlage desselben Gewerks. Sonst die nächste freie Nummer nach `like`.
pub fn new_page_number(pages: &[(i64, String)], title: &str, like: i64) -> Option<i64> {
    use msformat::session::pages::{is_plant_code, plants_of};
    let taken = |n: i64| pages.iter().any(|p| p.0 == n);
    let after = |n: i64| (n + 1..10000).find(|x| !taken(*x));
    let Some(code) = title.split_whitespace().next().filter(|w| is_plant_code(w)) else { return after(like) };
    let plants = plants_of(pages);
    if let Some(p) = plants.iter().find(|p| p.0.eq_ignore_ascii_case(code)) {
        return after(p.2.iter().copied().max().unwrap_or(like));
    }
    let split = |c: &str| -> (String, i64) {
        let l: String = c.chars().take_while(|ch| ch.is_ascii_alphabetic()).collect::<String>().to_uppercase();
        let d = c[l.len()..].parse().unwrap_or(0);
        (l, d)
    };
    let (letters, number) = split(code);
    // die Anlage desselben Gewerks mit der grössten kleineren Nummer, sonst die letzte dieses Gewerks
    let same: Vec<(i64, i64)> = plants.iter().filter(|p| split(&p.0).0 == letters).map(|p| (split(&p.0).1, p.2.iter().copied().max().unwrap_or(0))).collect();
    let prev = same.iter().filter(|p| p.0 < number).max_by_key(|p| p.0).or_else(|| same.iter().max_by_key(|p| p.0));
    match prev {
        Some((_, last)) => (1..=999).map(|k| (last / 10 + k) * 10).find(|s| (*s..*s + 10).all(|n| !taken(n))).or_else(|| after(*last)),
        None => after(like),
    }
}

/// Stand eines Blatts in zwei, drei Zeilen: Schienen, belegte und freie Pfade, Klemmenleisten. Erspart dem Agenten das
/// Lesen des ganzen Blatts, wenn er nur wissen muss, wo Platz ist.
pub fn page_state(doc: &Doc) -> String {
    let h = doc.header();
    let f = h.frame;
    if f[2] <= 200.0 {
        return "ohne Zeichenrahmen".into();
    }
    let (pw, first) = (h.path_width(), h.first_path());
    let count = (((f[0] + f[2] - h.zero[0]) / pw).floor() as i64).max(1);
    let mut used = vec![false; count as usize];
    let mut devices = 0;
    let mut strips: Vec<String> = Vec::new();
    for (a, b) in doc.groups() {
        let Some(sy) = (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb") else { continue };
        if sy.is_locked() {
            continue;
        }
        let kind = sy.raw_get("kind").unwrap_or_default();
        // Verweise der Schienen am Rand belegen keinen Pfad
        if kind.contains("Abb_prv") || kind.contains("Abb_nxt") {
            continue;
        }
        let Some(p) = sy.raw_nums("pt").filter(|v| v.len() >= 2) else { continue };
        let i = ((p[0] - h.zero[0]) / pw).floor() as i64;
        if i >= 0 && i < count {
            used[i as usize] = true;
        }
        devices += 1;
        if kind.trim() == "MKle_X" {
            if let Some(t) = (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "sKen").and_then(|o| o.text()) {
                let t = t.trim().replace('\n', " ");
                if !t.is_empty() && !strips.contains(&t) {
                    strips.push(t);
                }
            }
        }
    }
    let rails: Vec<String> = crate::kits::rails_of(doc).into_iter().filter(|r| r.x1 - r.x0 >= f[2] * 0.4).map(|r| r.name).collect();
    let ranges = |want: bool| -> String {
        let mut out: Vec<String> = Vec::new();
        let mut i = 0;
        while i < used.len() {
            if used[i] != want {
                i += 1;
                continue;
            }
            let a = i;
            while i + 1 < used.len() && used[i + 1] == want {
                i += 1;
            }
            out.push(if a == i { format!("{}", a as i64 + first) } else { format!("{}–{}", a as i64 + first, i as i64 + first) });
            i += 1;
        }
        if out.is_empty() {
            "keine".into()
        } else {
            out.join(", ")
        }
    };
    if devices == 0 && rails.is_empty() {
        return "leer (nur Formular)".into();
    }
    let mut s = format!("Schienen {}. Belegte Pfade: {}. Freie Pfade: {}.", if rails.is_empty() { "keine".to_string() } else { rails.join(" ") }, ranges(true), ranges(false));
    if !strips.is_empty() {
        s.push_str(&format!(" Klemmenleisten: {}.", strips.join(", ")));
    }
    s
}

/// Symbole (ab Objekt `from`), die nicht auf der Höhe ihrer Art liegen: (Handle, Meldung). Für das Prüfen eines
/// Vorschlags: `from` = erstes neues Objekt.
pub fn check(aufbau: &Aufbau, doc: &Doc, from: usize) -> Vec<(usize, String)> {
    let h = doc.header();
    if h.frame[3] <= 200.0 {
        return Vec::new();
    }
    let rows: Vec<f64> = crate::feldabgang::terminal_rows(doc).into_iter().filter(|r| r.1.len() >= 2).map(|r| r.0).collect();
    let page = aufbau.for_page(doc);
    let mut out = Vec::new();
    for (a, b) in doc.groups() {
        if a < from {
            continue;
        }
        let Some(sy) = (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb") else { continue };
        let Some(band) = Band::of_kind(&sy.raw_get("kind").unwrap_or_default()) else { continue };
        if band == Band::Rails {
            continue;
        }
        let Some(p) = sy.raw_nums("pt").filter(|v| v.len() >= 2) else { continue };
        let want = page.y(&h, band);
        let ok = (p[1] - want).abs() < 0.5 || (band == Band::Terminals && rows.iter().any(|r| (r - p[1]).abs() < 0.5));
        if !ok {
            let tag = (a..=b)
                .map(|i| &doc.objects[i])
                .find(|o| o.raw_kind() == "sKen")
                .and_then(|o| o.text())
                .map(|t| t.trim().replace('\n', " "))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "ohne Kennzeichen".into());
            out.push((a, format!("Blattaufbau, {}: {tag} liegt auf y {:.0}, richtig ist y {:.0}", band.name(), p[1], want)));
        }
    }
    out
}

/// Was auf einem Blatt deutlich neben dem Aufbau liegt (mehr als 60 pt, also nicht bloss eine Spielart), je Band in
/// einem Satzteil: „Klemmen auf y 834 statt 434 (9)“. `None`: nichts. Damit fällt einem Agenten ein verzeichnetes Blatt
/// von selbst auf, ohne dass er danach sucht.
pub fn deviations(aufbau: &Aufbau, doc: &Doc) -> Option<String> {
    let h = doc.header();
    if h.frame[3] <= 200.0 {
        return None;
    }
    let page = aufbau.for_page(doc);
    let mut by: BTreeMap<Band, Vec<f64>> = BTreeMap::new();
    for (a, b) in doc.groups() {
        let Some(sy) = (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb") else { continue };
        let Some(band) = Band::of_kind(&sy.raw_get("kind").unwrap_or_default()) else { continue };
        let Some(p) = sy.raw_nums("pt").filter(|v| v.len() >= 2) else { continue };
        if p[1] < h.frame[1] || p[1] > h.frame[1] + h.frame[3] {
            continue;
        }
        if (p[1] - page.y(&h, band)).abs() > 60.0 {
            by.entry(band).or_default().push(p[1]);
        }
    }
    let parts: Vec<String> = by
        .into_iter()
        .filter_map(|(band, ys)| {
            let (y, _) = mode(ys.iter().copied())?;
            Some(format!("{} auf y {:.0} statt {:.0} ({})", band.name(), y, page.y(&h, band), ys.len()))
        })
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_map_to_their_band() {
        assert_eq!(Band::of_kind("MGer_M"), Some(Band::Field));
        assert_eq!(Band::of_kind(" MGer_B "), Some(Band::Field));
        assert_eq!(Band::of_kind("mKle_X"), Some(Band::Terminals));
        assert_eq!(Band::of_kind("MKab_W"), Some(Band::Cable));
        assert_eq!(Band::of_kind("mGer_F"), Some(Band::Protect));
        assert_eq!(Band::of_kind("MKon_Q"), Some(Band::Protect));
        assert_eq!(Band::of_kind("MKon_K"), Some(Band::Switch));
        assert_eq!(Band::of_kind("LAbb_inp"), Some(Band::Plc));
        // Kontakte, Kästen und Verweise haben keine feste Höhe
        for k in ["LKon_NS", "LGer", "lAbb_nxt", "", "M"] {
            assert_eq!(Band::of_kind(k), None, "{k}");
        }
    }

    #[test]
    fn the_default_keeps_cabinet_above_field() {
        let a = Aufbau::default_for(1108.0);
        assert!(a.rails > a.protect && a.protect > a.plc && a.plc > a.switch && a.switch > a.terminals && a.terminals > a.cable && a.cable > a.field && a.field > 0.0, "{a:?}");
        assert_eq!(a.bands(), crate::feldabgang::Bands::default());
        assert_eq!(a.sheets, 0);
    }

    #[test]
    fn heights_follow_the_form_and_its_grid() {
        let mut a = Aufbau::default_for(1108.0);
        a.terminals = 390.0;
        a.field = 230.0;
        let h = PageHeader { frame: [40.0, 40.0, 1600.0, 1108.0], zero: [40.0, 114.0], grid: 10.0, ..Default::default() };
        assert_eq!(a.y(&h, Band::Terminals), 434.0);
        assert_eq!(a.y(&h, Band::Field), 274.0);
        // halb so hohes Formular: im Verhältnis, im Raster ab Nullpunkt
        let h2 = PageHeader { frame: [0.0, 0.0, 800.0, 554.0], zero: [0.0, 4.0], grid: 10.0, ..Default::default() };
        assert_eq!(a.y(&h2, Band::Terminals), 194.0);
        let text = a.brief(&h);
        assert!(text.contains("Klemmen: y 434") && text.contains("Stellantrieb, Heizung): y 274") && text.contains("Vorgabe"), "{text}");
    }

    #[test]
    fn a_new_sheet_goes_where_its_plant_is() {
        let p = |n: i64, t: &str| (n, t.to_string());
        let pages = vec![
            p(1, "Deckblatt"),
            p(2, "Adressen"),
            p(100, "H01 Fernwärme / Anlagedeckblatt"),
            p(101, "H01 Fernwärme Pumpe"),
            p(130, "H12 Gruppe FBH / Anlagedeckblatt"),
            p(131, "H12 Gruppe FBH Pumpe"),
            p(200, "L01 Lüftung"),
        ];
        // bestehende Anlage: hinter ihre Blätter
        assert_eq!(new_page_number(&pages, "H12 Gruppe FBH Ventil", 1), Some(132));
        // neue Anlage: nächster freier Zehnerblock nach der Anlage davor, nicht Blatt 3
        assert_eq!(new_page_number(&pages, "H13 Heizgruppe", 1), Some(140));
        assert_eq!(new_page_number(&pages, "H02 Boiler", 1), Some(110));
        // ohne Kürzel: nach dem Vorbild
        assert_eq!(new_page_number(&pages, "Klappenantriebe", 131), Some(132));
        assert_eq!(new_page_number(&pages, "K01 Kälte", 131), Some(132));
    }

    #[test]
    fn mode_takes_the_most_frequent_height() {
        assert_eq!(mode([390.0, 390.0, 910.0, 390.2].into_iter()), Some((390.0, 3)));
        assert_eq!(mode(std::iter::empty()), None);
    }
}
