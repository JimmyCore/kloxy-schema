//! The layout and the state of a sheet as text for the agents.

use super::aufbau::Aufbau;
use super::band::Band;
use kxewf::doc::{Doc, PageHeader};
use kxewf::model;
use kxmodel::{Class, Role};

impl Aufbau {
    /// Where the layout comes from, as a phrase.
    pub fn source(&self) -> String {
        match self.sheets {
            0 => "Vorgabe, das Projekt hat noch keine Stromlaufblätter".into(),
            // the sheets do not agree: say honestly that the heights do not come from them
            _ if !self.is_learned(Band::Terminals) => "Vorgabe, die Stromlaufblätter dieses Projekts sind nicht einheitlich aufgebaut".into(),
            n => format!("abgelesen aus {n} Stromlaufblättern dieses Projekts"),
        }
    }

    /// The layout as task text for the agents, with absolute heights for a sheet with header `h`.
    pub fn brief(&self, h: &PageHeader) -> String {
        let n = |v: f64| if (v - v.round()).abs() < 0.05 { format!("{}", v.round() as i64) } else { format!("{v:.1}") };
        let y = |b: Band| n(self.y(h, b));
        let f = h.frame;
        let (pw, first) = (h.path_width(), h.first_path());
        let last = first + (((f[0] + f[2] - h.zero[0]) / pw).floor() as i64 - 1).max(0);
        // read uniformly: applies everywhere; default: applies to new sheets, existing ones keep their rows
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

/// State of a sheet in two or three lines: rails, used and free paths, terminal strips. Saves the agent from reading
/// the whole sheet when it only needs to know where there is room.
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
    for d in &model::sheet(doc).devices {
        // references of the rails at the edge occupy no path
        if d.class == Class::Break {
            continue;
        }
        let i = ((d.at[0] - h.zero[0]) / pw).floor() as i64;
        if i >= 0 && i < count {
            used[i as usize] = true;
        }
        devices += 1;
        if d.class == Class::Terminal && d.role == Role::Main {
            let t = d.tag();
            if !t.is_empty() && !strips.contains(&t) {
                strips.push(t);
            }
        }
    }
    let rails: Vec<String> = crate::wiring::kits::rails_of(&model::sheet(doc)).into_iter().filter(|r| r.x1 - r.x0 >= f[2] * 0.4).map(|r| r.name).collect();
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
