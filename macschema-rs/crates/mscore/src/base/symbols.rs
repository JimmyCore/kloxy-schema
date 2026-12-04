//! Symbolbuch: Bibliotheken finden, Index, Suche, Schnellauswahl, Vorschau. Grundlage des Symbol-Wählers (Aufgabe 1).
//! Die Bibliotheken kommen aus den Einstellungen (`settings`), den bisherigen Einstellungen (`app.ron`, nur gelesen, E9) oder aus dem Standardordner.

use msformat::draw::{symbol_prims, Item};
use msformat::library::{Library, SymbolFile};
use msproject::agent_tools::{sym_index, SymInfo};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Alltags-Symbole des Elektroschemas: (Beschriftung, Wörter im Symbolnamen).
const QUICK: &[(&str, &[&str])] = &[
    ("Klemme", &["klemme"]),
    ("Motor 3~", &["drehstrommotor", "motor"]),
    ("Schütz", &["schütz -11", "schütz"]),
    ("Hilfsschütz", &["hilfsschütz"]),
    ("Schliesser", &["schliesser"]),
    ("Öffner", &["öffner"]),
    ("Taster", &["taster"]),
    ("Motorschutz", &["motorschutzschalter"]),
    ("LS", &["ls 1l", "leitungsschutz"]),
    ("Sicherung", &["sicherung"]),
    ("Leuchte", &["glühlampe", "leuchtmelder", "lampe"]),
    ("Thermorelais", &["thermorelais"]),
];

/// Alltags-Symbole des Prinzipschemas: (Bibliotheks-Ids, Wörter im Namen als Rückfall).
const QUICK_PRINCIPLE: &[(&[&str], &[&str])] = &[
    (&["FHP001", "KTM003"], &["pumpe"]),
    (&["FHP002", "KTY001"], &["durchgangsventil", "absperr"]),
    (&["FHP005"], &["regelventil 2-weg"]),
    (&["FHP006", "KTY003"], &["dreiwegventil"]),
    (&["FHP003"], &["rückschlag"]),
    (&["FHP004"], &["strangregulier"]),
    (&["FHP008", "KTZ001"], &["luftklappe"]),
    (&["FHP031", "KTL001"], &["ventilator"]),
    (&["FHP019", "KTD008"], &["wärmetauscher"]),
    (&["FHP032", "KTE001"], &["lufterhitzer"]),
    (&["FHP033", "KTE003"], &["luftkühler"]),
    (&["FHP034", "KTE008"], &["luftfilter"]),
    (&["FHP016", "KTD004"], &["heizkessel"]),
    (&["FHP017", "KTD006"], &["speicher"]),
    (&["FHP018"], &["pufferspeicher"]),
    (&["FHP007"], &["ausdehnungsgefäss", "ausdehnung"]),
    (&["FHP010"], &["sicherheitsventil"]),
    (&["FHP011"], &["wärmepumpe"]),
    (&["FHP020"], &["heizkörper"]),
    (&["FHP022"], &["verteiler"]),
    (&["FHP039", "KTB002"], &["temperaturfühler"]),
    (&["FHP040", "KTB004"], &["feuchtefühler"]),
    (&["FHP041", "KTB008"], &["drucksensor", "pressostat"]),
    (&["FHP013"], &["wärmerückgewinnung"]),
];

/// Ein Treffer für den Wähler.
#[derive(Serialize, Clone, Debug)]
pub struct SymHit {
    pub id: String,
    pub name: String,
    pub group: String,
    /// Prinzip-Symbol (HLK) oder Elektro-Symbol
    pub principle: bool,
    pub device: bool,
    /// Beschriftung der Schnellauswahl, sonst leer
    pub label: String,
}

#[derive(Default)]
pub struct SymbolBook {
    pub(crate) libs: Vec<Library>,
    pub(crate) index: Option<Rc<Vec<SymInfo>>>,
    pub(crate) cache: HashMap<PathBuf, Option<Rc<SymbolFile>>>,
    /// zuletzt gesetzte Symbol-Ids, neueste zuerst
    recent: Vec<String>,
}

/// Bibliothekspfade der bisherigen Einstellungen (nur lesen) und der Standardordner.
pub fn library_paths() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        if p.join("_index.txt").exists() && !out.iter().any(|q| same_dir(q, &p)) {
            out.push(p);
        }
    };
    // zuerst die Bibliotheken der Einstellungen (Paket E), dann der Fund in der alten `app.ron` und der Standardordner
    for p in crate::base::settings::libraries() {
        add(p);
    }
    if let Some(app) = std::env::var_os("APPDATA") {
        let ron = Path::new(&app).join("Schema-Editor").join("data").join("app.ron");
        if let Ok(text) = std::fs::read_to_string(&ron) {
            let mut rest = text.as_str();
            while let Some(i) = rest.find(".ewl") {
                let before = &rest[..i + 4];
                let start = before.rfind('"').map(|k| k + 1).unwrap_or(0);
                let mut p = before[start..].to_string();
                while p.contains("\\\\") {
                    p = p.replace("\\\\", "\\");
                }
                add(PathBuf::from(p));
                rest = &rest[i + 4..];
            }
        }
    }
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(e) = std::env::current_exe() {
        starts.push(e);
    }
    if let Ok(c) = std::env::current_dir() {
        starts.push(c);
    }
    'outer: for s in starts {
        for anc in s.ancestors() {
            for rel in ["vendor/ewf/referenz/MacSchema_Data/Symbols.ewl", "MacSchema_Data/Symbols.ewl"] {
                let p = anc.join(rel);
                if p.join("_index.txt").exists() {
                    add(p);
                    break 'outer;
                }
            }
        }
    }
    // die eigene Elektro-Bibliothek («Firma Elektro»: Klemmen, Leiter, Verweise, Schutz- und Schaltgeräte, Motor …, beim
    // Programmstart angelegt, `ensure_own_libraries`). Sie steht hinter den gewählten Bibliotheken, weil die erste
    // Bibliothek Formular- und Artikelordner bestimmt; beim Nachschlagen geht sie trotzdem vor (`is_own_library`)
    add(own_electro_library(&crate::base::settings::company_dir()));
    // die aus den Herstellerdaten erzeugten SPS-Symbole zuletzt (`plc.place` legt sie beim ersten Gebrauch an): die erste
    // Bibliothek bestimmt den Formularordner, das darf nicht die erzeugte sein
    let plc = msproject::plcsymbols::library_root(&crate::base::settings::company_dir());
    if plc.join("_index.txt").exists() && !out.iter().any(|q| same_dir(q, &plc)) {
        out.push(plc);
    }
    out
}

/// Ordner der eigenen Elektro-Bibliothek im Firmenordner.
pub fn own_electro_library(company: &Path) -> PathBuf {
    company.join("Symbole").join(format!("{}.ewl", msproject::elektrosymbols::LIB_NAME))
}

/// Beim Programmstart: die eigene Elektro-Bibliothek in den Firmenordner schreiben (erneuert die eigenen Symbole,
/// lässt Symbole, die jemand dazugelegt hat, stehen). Fehler (Ordner schreibgeschützt) sind still: dann gilt,
/// was schon da ist.
pub fn ensure_own_libraries() {
    let _ = msproject::elektrosymbols::create_electro_library(&crate::base::settings::company_dir());
}

/// Gehört das Symbol zu einer eigenen Firmenbibliothek (Kasten, Elektro)? Die gehen beim Nachschlagen vor.
pub fn is_own_library(path: &Path) -> bool {
    let p = path.to_string_lossy();
    [msproject::kastenlib::LIB_NAME, msproject::elektrosymbols::LIB_NAME].iter().any(|n| p.contains(&format!("{n}.ewl")))
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

impl SymbolBook {
    pub fn load(paths: &[PathBuf]) -> SymbolBook {
        SymbolBook { libs: paths.iter().map(|p| Library::open(p)).collect(), ..Default::default() }
    }

    pub fn libraries(&self) -> &[Library] {
        &self.libs
    }

    pub fn is_empty(&self) -> bool {
        self.libs.is_empty()
    }

    pub fn index(&mut self) -> Rc<Vec<SymInfo>> {
        sym_index(&mut self.index, &self.libs)
    }

    pub fn symbol(&mut self, path: &Path) -> Option<Rc<SymbolFile>> {
        self.cache.entry(path.to_path_buf()).or_insert_with(|| SymbolFile::load(path).ok().map(Rc::new)).clone()
    }

    pub fn find(&mut self, id: &str) -> Option<SymInfo> {
        self.index().iter().find(|s| s.id.eq_ignore_ascii_case(id)).map(|s| SymInfo { id: s.id.clone(), name: s.name.clone(), kind: s.kind.clone(), device: s.device, frame: s.frame, pins: s.pins.clone(), path: s.path.clone(), group: s.group.clone() })
    }

    /// Die in dieser Sitzung gesetzten Symbol-Ids, neueste zuerst (Symbol-Explorer, Knoten „Zuletzt verwendet“).
    pub fn recent(&self) -> &[String] {
        &self.recent
    }

    pub fn remember(&mut self, id: &str) {
        self.recent.retain(|r| r != id);
        self.recent.insert(0, id.to_string());
        self.recent.truncate(12);
    }

    fn hit(s: &SymInfo, label: &str) -> SymHit {
        SymHit { id: s.id.clone(), name: s.name.clone(), group: s.group.clone(), principle: is_principle(s), device: s.device, label: label.into() }
    }

    /// Suche über Name, Id und Gruppe: alle Wörter müssen vorkommen. Treffer der gewünschten Art zuerst.
    pub fn search(&mut self, query: &str, principle: bool, max: usize) -> Vec<SymHit> {
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
        if words.is_empty() {
            return vec![];
        }
        let idx = self.index();
        let mut hits: Vec<(i32, SymHit)> = idx
            .iter()
            .filter_map(|s| {
                let (name, id, group) = (s.name.to_lowercase(), s.id.to_lowercase(), s.group.to_lowercase());
                if !words.iter().all(|w| name.contains(w) || id.contains(w) || group.contains(w)) {
                    return None;
                }
                let mut score = 0;
                for w in &words {
                    if name.starts_with(w) {
                        score += 4;
                    } else if name.contains(w) {
                        score += 2;
                    }
                    if id == *w {
                        score += 8;
                    }
                }
                if is_principle(s) == principle {
                    score += 6;
                }
                // Schaltschrank-Ansichten sind keine Schaltplan-Symbole: nur finden, wenn man sie ausdrücklich sucht
                if group.contains("schaltschrank") && !words.iter().any(|w| w.contains("schaltschrank")) {
                    score -= 12;
                }
                if s.device {
                    score += 1;
                }
                Some((score, Self::hit(s, "")))
            })
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        hits.into_iter().take(max).map(|h| h.1).collect()
    }

    /// Ohne Suchtext: zuletzt gesetzte, dann die Alltags-Symbole der Blattart.
    pub fn quick(&mut self, principle: bool) -> Vec<SymHit> {
        let idx = self.index();
        let mut out: Vec<SymHit> = Vec::new();
        for id in self.recent.clone() {
            if let Some(s) = idx.iter().find(|s| s.id == id) {
                if is_principle(s) == principle {
                    out.push(Self::hit(s, "Zuletzt"));
                }
            }
        }
        if principle {
            for (ids, words) in QUICK_PRINCIPLE {
                let by_id = ids.iter().find_map(|i| idx.iter().find(|s| s.id == *i));
                let hit = by_id.or_else(|| words.iter().find_map(|w| idx.iter().find(|s| s.kind.trim().is_empty() && s.name.to_lowercase().contains(w))));
                if let Some(s) = hit {
                    if !out.iter().any(|h| h.id == s.id) {
                        out.push(Self::hit(s, "Häufig"));
                    }
                }
            }
        } else {
            for (label, words) in QUICK {
                let hit = words.iter().find_map(|w| idx.iter().find(|s| s.name.to_lowercase().contains(w)));
                if let Some(s) = hit {
                    if !out.iter().any(|h| h.id == s.id) {
                        out.push(Self::hit(s, label));
                    }
                }
            }
        }
        out
    }

    /// Wie `items`, mit dem Symbol gedreht und gespiegelt (`msformat::session::ops_of`): das Schattenbild des Symbol-Werkzeugs.
    /// Der Rahmen ist der umschliessende Rahmen der gedrehten Ecken.
    pub fn items_ops(&mut self, id: &str, ops: &[msformat::session::Transform]) -> Option<(Vec<Item>, [f64; 4])> {
        let info = self.find(id)?;
        let sym = self.symbol(&info.path)?;
        let items = msformat::draw::symbol_prims_ops(&sym, [0.0, 0.0], ops).into_iter().map(|prim| Item { prim, obj: None }).collect();
        let f = sym.frame();
        let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for c in [[f[0], f[1]], [f[0] + f[2], f[1]], [f[0], f[1] + f[3]], [f[0] + f[2], f[1] + f[3]]] {
            let q = ops.iter().fold(c, |p, op| msformat::session::transform_point(*op, [0.0, 0.0], p));
            bb = [bb[0].min(q[0]), bb[1].min(q[1]), bb[2].max(q[0]), bb[3].max(q[1])];
        }
        Some((items, [bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]]))
    }

    /// Zeichenliste des Symbols um den Einfügepunkt (0, 0), für Vorschau und Schattenbild.
    pub fn items(&mut self, id: &str) -> Option<(Vec<Item>, [f64; 4])> {
        let info = self.find(id)?;
        let sym = self.symbol(&info.path)?;
        let items = symbol_prims(&sym, [0.0, 0.0]).into_iter().map(|prim| Item { prim, obj: None }).collect();
        Some((items, sym.frame()))
    }
}

/// Prinzip-Symbol: HLK-Bibliothek, Firmenbibliothek „Firma HLK“ oder Symbol ohne Geräteart.
pub fn is_principle(s: &SymInfo) -> bool {
    let g = s.group.to_lowercase();
    g.contains("hlk") || g.contains("firma")
}
