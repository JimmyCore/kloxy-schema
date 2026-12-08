//! Symbolbuch: Bibliotheken finden, Index, Suche, Schnellauswahl, Vorschau. Grundlage des Symbol-Wählers (Aufgabe 1).
//! Die Bibliotheken kommen aus den Einstellungen (`settings`), den bisherigen Einstellungen (`app.ron`, nur gelesen, E9) oder aus dem Standardordner.

use msformat::draw::{symbol_prims, Item};
use msformat::library::{Library, SymbolFile};
use msproject::agent_tools::{sym_index, SymInfo};
use msproject::symfind::{self, Origin, Prepared, Query};
use msproject::symgroups::{self, Einordnung, Entry};
use msproject::symlibs::{self, Arranged, Lib, LibPref};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
    /// Fachgruppe (`msproject::symgroups::FACH`, `antriebe`)
    pub fach: String,
    /// aus einer eigenen Bibliothek (Firmenordner)
    pub own: bool,
    /// Bibliothek in Worten (Grundsymbole, Firma Elektro …)
    pub library: String,
    /// Suchwort, über das der Treffer kam, wenn nicht über den Namen (Synonym, eigenes Suchwort, Fachgruppe)
    pub via: String,
    /// steht am Ende: anderer Arbeitsbereich oder Schrankansicht
    pub aside: bool,
    /// Name der Familie («Schütz»), leer, wenn das Symbol allein steht
    pub family: String,
    /// alle Varianten der Familie in ihrer Reihenfolge, dieses Symbol eingeschlossen; leer, wenn es allein steht
    pub variants: Vec<SymVariant>,
}

/// Eine Variante einer Familie (`msproject::symfamily`).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SymVariant {
    pub id: String,
    /// Name der Variante («-11»)
    pub label: String,
}

/// Vorbereiteter Index mit dem Index (Zeiger) und Stand der Bibliotheken, für die er gilt.
type PrepCache = (*const Vec<SymInfo>, u64, Rc<Vec<Prepared>>);

#[derive(Default)]
pub struct SymbolBook {
    pub(crate) libs: Vec<Library>,
    pub(crate) index: Option<Rc<Vec<SymInfo>>>,
    pub(crate) cache: HashMap<PathBuf, Option<Rc<SymbolFile>>>,
    /// zuletzt gesetzte Symbol-Ids, neueste zuerst
    recent: Vec<String>,
    /// Wahl des Firmenstandards je Rolle (`Standard::symbol_roles`), beim ersten Gebrauch gelesen
    roles: Option<BTreeMap<String, String>>,
    /// Index für die Suche vorbereitet (Fachgruppe, eigene Bibliothek, Suchwörter), gilt für diesen Index und Stand
    prep: Option<PrepCache>,
    /// wie oft ein Symbol gesetzt wurde (aus den Einstellungen, beim ersten Gebrauch gelesen)
    uses: Option<HashMap<String, u32>>,
    /// Einstellung der Bibliotheken (Reihenfolge, Name, ein/aus; fremde mit eigener Fassung zeigen), sonst aus den
    /// Einstellungen
    lib_prefs: Option<(Vec<LibPref>, bool)>,
    /// erstes Gerätesymbol je Artikelgruppe (klein), für diesen Stand der Bibliotheken (`symbol_of_group`)
    groups: Option<(u64, Rc<HashMap<String, String>>)>,
}

/// Bibliothek eines Symbols in Worten ohne eigenen Namen: der Ordnername ohne `.ewl`, die mitgelieferte heisst
/// «Grundsymbole» (`symlibs::default_name`).
pub fn library_label(path: &Path) -> String {
    symlibs::default_name(path)
}

/// Ordner der Symbole im Firmenordner (Bibliotheken, `ports.json`, `einordnung.json`).
pub fn company_symbols_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Symbole")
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
    // die Bibliotheken des Firmenordners (`company_libraries`): die eigene Elektro-Bibliothek («Firma Elektro», beim
    // Programmstart angelegt, `ensure_own_libraries`), die des Symbol-Editors, eingelesene, eine alte Kasten-Bibliothek … Sie
    // stehen hinter den gewählten Bibliotheken, weil die erste Bibliothek Formular- und Artikelordner bestimmt; beim
    // Nachschlagen gehen die eigenen trotzdem vor (`is_own_library`)
    let company = crate::base::settings::company_dir();
    let plc = msproject::plcsymbols::library_root(&company);
    for p in company_libraries(&company) {
        if !same_dir(&p, &plc) {
            add(p);
        }
    }
    // die aus den Herstellerdaten erzeugten SPS-Symbole zuletzt (`plc.place` legt sie beim ersten Gebrauch an): die erste
    // Bibliothek bestimmt den Formularordner, das darf nicht die erzeugte sein
    if plc.join("_index.txt").exists() && !out.iter().any(|q| same_dir(q, &plc)) {
        out.push(plc);
    }
    out
}

/// Alle Bibliotheken (`*.ewl` mit `_index.txt`) in `<Firma>/Symbole`: die eigene Elektro-Bibliothek zuerst, dann die
/// übrigen nach Namen. So bleibt jede Bibliothek, die der Symbol-Editor oder ein Import dort anlegt, nach dem Neustart
/// geladen, ohne dass sie in den Einstellungen stehen muss.
pub fn company_libraries(company: &Path) -> Vec<PathBuf> {
    let electro = own_electro_library(company);
    let mut rest: Vec<PathBuf> = std::fs::read_dir(company.join("Symbole"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("ewl")).unwrap_or(false) && p.join("_index.txt").is_file() && *p != electro)
        .collect();
    rest.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
    let mut out = Vec::new();
    if electro.join("_index.txt").is_file() {
        out.push(electro);
    }
    out.extend(rest);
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

/// Gehört das Symbol (oder die Bibliothek) zu einer eigenen: im Firmenordner oder eine «Firma …». Die gehen ohne
/// Einstellung beim Nachschlagen und in der Suche vor.
pub fn is_own_library(path: &Path) -> bool {
    path.starts_with(company_symbols_dir()) || symlibs::key_of(path).starts_with("firma")
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Eine Rolle (`msproject::roles`), die ein Symbol bedient.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RoleUse {
    /// Schlüssel im Firmenstandard (`klemme.erste`)
    pub key: String,
    pub label: String,
}

/// Zähler der Änderungen an den Bibliotheken (neu geladen, Symbol gespeichert, geändert, gelöscht): die Oberfläche
/// vergleicht ihn und verwirft dann Symbolbaum, Zeichenlisten und Vorschaubilder.
static REV: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Stand der Bibliotheken (siehe `REV`).
pub fn rev() -> u64 {
    REV.load(std::sync::atomic::Ordering::Relaxed)
}

/// Die Bibliotheken haben sich geändert.
pub fn bump_rev() {
    REV.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

impl SymbolBook {
    pub fn load(paths: &[PathBuf]) -> SymbolBook {
        bump_rev();
        SymbolBook { libs: paths.iter().map(|p| Library::open(p)).collect(), ..Default::default() }
    }

    /// Andere Bibliotheken laden; Zuletzt, Zählung, Rollen und Einstellung der Bibliotheken bleiben.
    pub fn reload(&mut self, paths: &[PathBuf]) {
        let old = std::mem::take(self);
        *self = SymbolBook { recent: old.recent, roles: old.roles, uses: old.uses, lib_prefs: old.lib_prefs, ..SymbolBook::load(paths) };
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
        self.index().iter().find(|s| s.id.eq_ignore_ascii_case(id)).cloned()
    }

    /// Wahl des Firmenstandards je Rolle (Rolle → Symbol-Id); beim ersten Gebrauch aus dem Firmenordner gelesen.
    pub fn chosen_roles(&mut self) -> &BTreeMap<String, String> {
        self.roles.get_or_insert_with(|| msproject::standard::Standard::load(&crate::docs::projdata::company_dir()).map(|s| s.symbol_roles).unwrap_or_default())
    }

    /// Wahl je Rolle setzen (nach dem Speichern des Firmenstandards, in Tests).
    pub fn set_roles(&mut self, chosen: BTreeMap<String, String>) {
        self.roles = Some(chosen);
        bump_rev();
    }

    /// Das Symbol einer Rolle (`msproject::roles`): Wahl des Firmenstandards, sonst Vorgabe, sonst Art und Name.
    pub fn role(&mut self, key: &str) -> Option<SymInfo> {
        let chosen = self.chosen_roles().clone();
        msproject::roles::resolve(&self.index(), &chosen, key).cloned()
    }

    /// Die Rollen, deren Symbol heute dieses ist (Wahl des Firmenstandards oder Vorgabe).
    pub fn roles_served_by(&mut self, id: &str) -> Vec<RoleUse> {
        msproject::roles::ROLES.iter().filter(|r| self.role(r.key).is_some_and(|s| s.id.eq_ignore_ascii_case(id.trim()))).map(|r| RoleUse { key: r.key.into(), label: r.label.into() }).collect()
    }

    /// Rollen, für die ein Symbol eine eigene Fassung des heutigen Symbols ist (`symlibs::is_version_of`, Art passt zur
    /// Rolle): nach «Kopie in Firmenbibliothek» lässt sich die Kopie so mit einem Klick für die Rolle verwenden.
    pub fn role_offers(&mut self, id: &str) -> Vec<RoleUse> {
        let Some(s) = self.find(id) else { return vec![] };
        msproject::roles::ROLES
            .iter()
            .filter(|r| msproject::roles::kind_fits(r, &s))
            .filter(|r| self.role(r.key).is_some_and(|c| !c.id.eq_ignore_ascii_case(&s.id) && symlibs::is_version_of(&s, &c)))
            .map(|r| RoleUse { key: r.key.into(), label: r.label.into() })
            .collect()
    }

    /// Die in dieser Sitzung gesetzten Symbol-Ids, neueste zuerst (Symbol-Explorer, Knoten „Zuletzt verwendet“).
    pub fn recent(&self) -> &[String] {
        &self.recent
    }

    pub fn remember(&mut self, id: &str) {
        self.recent.retain(|r| r != id);
        self.recent.insert(0, id.to_string());
        self.recent.truncate(12);
        // zählen, für die Rangfolge der Suche. In die Einstellungen (bleibt über den Neustart) nur, wenn sie in Gebrauch
        // sind (wie `remember_track`): sonst würde das Schreiben sie erst in Gebrauch setzen. Ein Fehler beim Schreiben ist
        // nicht schlimm.
        let key = id.trim().to_uppercase();
        let uses = self.uses_mut();
        *uses.entry(key.clone()).or_default() += 1;
        let n = uses[&key];
        if crate::base::settings::started() {
            let _ = crate::base::settings::update(&serde_json::json!({ "symbols": { "uses": { key: n } } }));
        }
    }

    fn uses_mut(&mut self) -> &mut HashMap<String, u32> {
        self.uses.get_or_insert_with(|| crate::base::settings::with(|s| s.symbols.uses.iter().map(|(k, v)| (k.to_uppercase(), *v)).collect()))
    }

    /// Einstellung der Bibliotheken: Reihenfolge, Name und ein/aus je Bibliothek, und ob fremde Symbole mit eigener
    /// Fassung angeboten werden. Gesetzt (`set_library_prefs`) oder aus den Einstellungen.
    pub fn library_prefs(&self) -> (Vec<LibPref>, bool) {
        self.lib_prefs.clone().unwrap_or_else(|| crate::base::settings::with(|s| (s.symbols.libraries.clone(), s.symbols.show_duplicates)))
    }

    /// Einstellung der Bibliotheken für diese Sitzung setzen (nach dem Speichern in den Einstellungen, in Tests).
    pub fn set_library_prefs(&mut self, prefs: Vec<LibPref>, show_duplicates: bool) {
        self.lib_prefs = Some((prefs, show_duplicates));
        self.prep = None;
        bump_rev();
    }

    /// Reihenfolge, Name und ein/aus je geladener Bibliothek (in der Reihenfolge von [`Self::libraries`]).
    pub fn arranged(&self) -> Vec<Arranged> {
        let libs: Vec<Lib> = self.libs.iter().map(|l| Lib { root: &l.root, own: is_own_library(&l.root) }).collect();
        symlibs::arrange(&libs, &self.library_prefs().0)
    }

    /// Prinzip-Symbol nach dem Fachgebiet seiner Bibliothek (Einstellungen › Bibliotheken; ohne Wahl am Namen der Gruppe).
    pub fn principle_of(&self, s: &SymInfo) -> bool {
        let field = self.library_of(&s.path).and_then(|l| self.arranged().get(l).map(|a| a.field)).unwrap_or_default();
        msproject::symgroups::principle_in(s, field)
    }

    /// Stelle der Bibliothek eines Symbols in [`Self::libraries`].
    pub fn library_of(&self, path: &Path) -> Option<usize> {
        self.libs.iter().position(|l| path.starts_with(&l.root))
    }

    /// Fachgruppe und Suchwörter aus der Begleitdatei des Firmenordners (`Symbole/einordnung.json`).
    pub fn einordnung(&self) -> Einordnung {
        Einordnung::load(&company_symbols_dir())
    }

    /// Einordnung eines Symbols (Fachgruppe, Suchwörter, Familie, Variante; leer: aus dem Symbol) in die Begleitdatei
    /// schreiben.
    pub fn set_einordnung(&mut self, id: &str, entry: &Entry) -> Result<(), String> {
        let dir = company_symbols_dir();
        let mut e = Einordnung::load(&dir);
        e.set(id, entry)?;
        e.save(&dir)?;
        self.prep = None;
        bump_rev();
        Ok(())
    }

    /// Der Index, für die Suche vorbereitet (einmal je Index und Stand der Bibliotheken).
    pub fn prepared(&mut self) -> Rc<Vec<Prepared>> {
        let idx = self.index();
        let key = (Rc::as_ptr(&idx), rev());
        if let Some((p, r, prep)) = &self.prep {
            if (*p, *r) == key && prep.len() == idx.len() {
                return prep.clone();
            }
        }
        let prep = Rc::new(symfind::prepare_with(&idx, &self.einordnung(), &self.origins(&idx)));
        self.prep = Some((key.0, key.1, prep.clone()));
        prep
    }

    /// Erstes Gerätesymbol einer Artikelgruppe (`<K3L-10>`): in der Reihenfolge der Bibliotheken, angebotene vor
    /// ausgeblendeten. Einmal je Stand der Bibliotheken gelesen (Setzen aus Artikel, Artikel in der Symbolsuche).
    pub fn symbol_of_group(&mut self, group: &str) -> Option<String> {
        let r = rev();
        if self.groups.as_ref().is_none_or(|(k, _)| *k != r) {
            let idx = self.index();
            let prep = self.prepared();
            let mut order: Vec<usize> = (0..idx.len()).filter(|&i| idx[i].device).collect();
            order.sort_by_key(|&i| (prep[i].off || prep[i].shadowed_by.is_some(), prep[i].rank));
            let mut m: HashMap<String, String> = HashMap::new();
            for i in order {
                if let Some(g) = self.symbol(&idx[i].path).and_then(|f| msformat::library::symbol_article_group(&f)) {
                    m.entry(g.trim().to_lowercase()).or_insert_with(|| idx[i].id.clone());
                }
            }
            self.groups = Some((r, Rc::new(m)));
        }
        let want = group.trim().trim_start_matches('<').trim_end_matches('>').to_lowercase();
        let m = &self.groups.as_ref()?.1;
        m.get(&group.trim().to_lowercase()).or_else(|| m.get(&want)).or_else(|| m.get(&format!("<{want}>"))).cloned()
    }

    /// Herkunft je Symbol des Index: Bibliothek (eigen, Stelle, Name, aus) und ob eine eigene Fassung es ersetzt
    /// (`symlibs::own_versions`; nur eigene Bibliotheken, die angeboten werden, ersetzen, und nur ohne die Einstellung
    /// «doppelte zeigen»).
    fn origins(&self, idx: &[SymInfo]) -> Vec<Origin> {
        let arr = self.arranged();
        let show = self.library_prefs().1;
        let mut out: Vec<Origin> = idx
            .iter()
            .map(|s| match self.library_of(&s.path) {
                Some(l) => Origin { own: is_own_library(&self.libs[l].root), rank: arr[l].rank, library: arr[l].name.clone(), off: arr[l].off, shadowed_by: None, field: arr[l].field },
                None => Origin { own: is_own_library(&s.path), rank: self.libs.len(), library: library_label(&s.path), ..Default::default() },
            })
            .collect();
        if !show {
            let mine: Vec<bool> = out.iter().map(|o| o.own && !o.off).collect();
            for (o, by) in out.iter_mut().zip(symlibs::own_versions(idx, &mine)) {
                o.shadowed_by = by;
            }
        }
        out
    }

    /// Die Varianten der Familie eines Symbols (Kennung, Name der Variante), dieses eingeschlossen; leer, wenn es allein
    /// steht. Das Symbol-Werkzeug wechselt damit am Zeiger (Tab).
    pub fn variants(&mut self, id: &str) -> Vec<SymVariant> {
        let idx = self.index();
        let prep = self.prepared();
        let Some(i) = idx.iter().position(|s| s.id.eq_ignore_ascii_case(id.trim())) else { return vec![] };
        symfind::variant_list(&idx, &prep, i).into_iter().map(|(id, label)| SymVariant { id, label }).collect()
    }

    /// Familie eines Symbols (`None`: steht allein).
    pub fn family(&mut self, id: &str) -> Option<msproject::symfamily::Member> {
        let idx = self.index();
        let prep = self.prepared();
        idx.iter().position(|s| s.id.eq_ignore_ascii_case(id.trim())).and_then(|i| prep[i].family.clone())
    }

    fn hit_at(idx: &[SymInfo], prep: &[Prepared], i: usize, label: &str) -> SymHit {
        let variants = symfind::variant_list(idx, prep, i).into_iter().map(|(id, label)| SymVariant { id, label }).collect();
        SymHit { family: prep[i].family.as_ref().map(|m| m.title.clone()).unwrap_or_default(), variants, ..Self::hit(&idx[i], &prep[i], label) }
    }

    fn hit(s: &SymInfo, p: &Prepared, label: &str) -> SymHit {
        SymHit {
            id: s.id.clone(),
            name: s.name.clone(),
            group: s.group.clone(),
            principle: p.principle,
            device: s.device,
            label: label.into(),
            fach: p.fach.into(),
            own: p.own,
            library: if p.library.is_empty() { library_label(&s.path) } else { p.library.clone() },
            via: String::new(),
            aside: false,
            family: String::new(),
            variants: vec![],
        }
    }

    /// Suche (`msproject::symfind`, dieselbe für Explorer, Einfg, Wähler und KI): eigene Bibliotheken vor fremden,
    /// Symbole der Blattart vor den anderen, dann wie gut die Wörter passen und wie oft das Symbol gesetzt wurde.
    pub fn search(&mut self, query: &str, principle: bool, max: usize) -> Vec<SymHit> {
        self.find_symbols(query, Some(principle), max)
    }

    /// Wie [`Self::search`]; `principle`: `None`, wenn die Blattart egal ist. `max` 0: alle Treffer.
    pub fn find_symbols(&mut self, query: &str, principle: Option<bool>, max: usize) -> Vec<SymHit> {
        let idx = self.index();
        let prep = self.prepared();
        let uses = self.uses_mut().clone();
        symfind::search(&idx, &prep, &Query { text: query, principle, max, uses: Some(&uses) })
            .into_iter()
            .map(|f| SymHit { via: f.via, aside: f.aside, ..Self::hit_at(&idx, &prep, f.i, "") })
            .collect()
    }

    /// Ohne Suchtext: zuletzt gesetzte, dann die Alltags-Symbole der Blattart.
    pub fn quick(&mut self, principle: bool) -> Vec<SymHit> {
        let idx = self.index();
        let prep = self.prepared();
        let at = |s: &SymInfo| idx.iter().position(|x| std::ptr::eq(x, s)).map(|i| prep[i].clone());
        let mut out: Vec<SymHit> = Vec::new();
        for id in self.recent.clone() {
            if let Some(i) = idx.iter().position(|s| s.id == id) {
                if prep[i].principle == principle {
                    out.push(Self::hit(&idx[i], &prep[i], "Zuletzt"));
                }
            }
        }
        // die Rollen der Blattart: dasselbe Symbol wie Klemmen-Werkzeug, Bauteile-Leiste und Feldabgang
        let chosen = self.chosen_roles().clone();
        for r in msproject::roles::ROLES.iter().filter(|r| r.principle == principle && !r.short.is_empty()) {
            if let Some(s) = msproject::roles::resolve(&idx, &chosen, r.key) {
                if let Some(p) = at(s).filter(|_| !out.iter().any(|h| h.id == s.id)) {
                    out.push(Self::hit(s, &p, if principle { "Häufig" } else { r.short }));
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

/// Prinzip-Symbol: aus der HLK-Bibliothek oder der Firmenbibliothek „Firma HLK“ und ohne elektrische Anschlüsse.
/// Elektro-Symbole der Firmenbibliotheken (Klemmen in „Firma Elektro“, Fühler und Antriebe in „Firma HLK“ mit
/// Anschlüssen) sind keine Prinzip-Symbole, auch wenn „Firma“ im Namen steht.
pub fn is_principle(s: &SymInfo) -> bool {
    symgroups::is_principle(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(group: &str, pins: usize) -> SymInfo {
        SymInfo {
            id: "X".into(),
            name: "x".into(),
            kind: String::new(),
            device: pins > 0,
            frame: [0.0; 4],
            pins: (0..pins).map(|k| (k.to_string(), [20.0 * k as f64, 0.0])).collect(),
            path: PathBuf::new(),
            group: group.into(),
        }
    }

    /// B6: „Firma“ im Namen macht kein Prinzip-Symbol; Elektro-Symbole mit Anschlüssen sind nie welche.
    #[test]
    fn principle_is_hlk_without_electric_pins() {
        assert!(!is_principle(&info("Firma Elektro Klemmen", 2)));
        assert!(!is_principle(&info("Firma Kasten Motoren", 4)));
        assert!(!is_principle(&info("Firma HLK Fühler", 3)), "Fühler mit Klemmen gehört ins Elektroschema");
        assert!(is_principle(&info("Firma HLK Prinzip HLK", 0)));
        assert!(is_principle(&info("HLK-Technik Ventile", 0)));
        assert!(!is_principle(&info("Elektrotechnik Motoren", 3)));
    }

    /// B1: jede Bibliothek im Firmenordner wird gefunden, die eigene Elektro-Bibliothek zuerst.
    #[test]
    fn company_libraries_finds_every_library() {
        let dir = std::env::temp_dir().join(format!("mscore-firmenlibs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sym = dir.join("Symbole");
        for name in ["Zeta.ewl", "Firma HLK.ewl", &format!("{}.ewl", msproject::elektrosymbols::LIB_NAME), "ohne Index.ewl", "Ordner"] {
            std::fs::create_dir_all(sym.join(name)).unwrap();
        }
        for name in ["Zeta.ewl", "Firma HLK.ewl", &format!("{}.ewl", msproject::elektrosymbols::LIB_NAME), "Ordner"] {
            std::fs::write(sym.join(name).join("_index.txt"), "SECTORS 0\nEND\nEOF\n").unwrap();
        }
        let names: Vec<String> = company_libraries(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, ["Firma Elektro.ewl", "Firma HLK.ewl", "Zeta.ewl"]);
        assert!(company_libraries(&dir.join("gibt-es-nicht")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// B3: jedes Laden der Bibliotheken ändert den Stand, den die Oberfläche vergleicht.
    #[test]
    fn loading_libraries_changes_the_rev() {
        let before = rev();
        let _ = SymbolBook::load(&[]);
        assert!(rev() > before);
    }
}
