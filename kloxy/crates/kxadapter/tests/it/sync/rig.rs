//! Three stores of the sample project: the one that is edited, the one the edits are synced into, and one the same
//! edits are made on directly, to say what the synced one must read like.

use kxadapter::ewf;
use kxewf::session::Session;
use kxmodel::edit::{Edit, FormDef, Schematic, SheetEdit, Symbol, SymbolBody, SymbolDef};
use kxmodel::{ElementId, SheetId};
use kxsdk::api::sync::{differences, sync, IdMap, Options, Report, SyncStore};
use std::collections::HashMap;
use std::sync::Arc;

pub(super) const PAGE: i64 = 102;

pub(super) struct Rig<S: SyncStore, T: SyncStore> {
    /// edited, the source of the sync
    pub a: S,
    /// the target of the sync
    pub t: T,
    /// the same edits made on the target's own kind of store
    pub direct: T,
    pub map: IdMap,
    defs: HashMap<String, Arc<SymbolDef>>,
    form: Arc<FormDef>,
    _p: Vec<kxtest::Projekt>,
}

/// A kloxy store of the project of `s`, with the symbol libraries of `s` and the EWF form reader; nothing is written.
fn kloxy_of(s: &mut Session, dir: &std::path::Path) -> kxkxp::store::Project {
    let c = ewf::to_kloxy(s);
    let mut folder = kxkxp::Folder::create(dir, c.data);
    for f in c.sheets {
        folder.put_sheet(f);
    }
    let mut k = kxkxp::store::Project::new(folder);
    k.set_symbols(Some(Arc::new(ewf::EwfSymbols::of(s))));
    k.set_forms(Some(Arc::new(ewf::EwfForms)));
    k
}

fn session(tag: &str, n: usize) -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("sync-{tag}-{n}"));
    let mut s = Session::open(p.path()).expect("the sample project");
    let lib = kxtest::vendor("MacSchema_Data/Symbols.ewl");
    s.symbol_lookup = Some(Arc::new(move |id: &str| kxewf::library::Library::open(&lib).find(id).and_then(|f| kxewf::library::SymbolFile::load(&f).ok())));
    (s, p)
}

/// The form of the sample sheet: its locked elements.
fn form_of(s: &mut Session) -> Arc<FormDef> {
    s.ensure_loaded(PAGE).unwrap();
    let mut doc = s.doc(PAGE).unwrap().clone();
    doc.objects.retain(|o| o.is_locked());
    Arc::new(FormDef { name: "Formular".into(), body: SymbolBody::Ewf(doc.to_bytes()) })
}

fn definitions(k: &kxkxp::store::Project) -> HashMap<String, Arc<SymbolDef>> {
    k.folder.data.symbols.iter().filter_map(|r| Some((r.name.clone(), Arc::new(r.definition()?)))).collect()
}

impl Rig<kxkxp::store::Project, Session> {
    /// A kloxy project is edited and synced into its EWF original.
    pub fn up(tag: &str) -> Self {
        let ((mut s1, p1), (s2, p2), (s3, p3)) = (session(tag, 1), session(tag, 2), session(tag, 3));
        let mut a = kloxy_of(&mut s1, &p1.dir().join("a.kxs"));
        let map = IdMap::identity(&mut a);
        let (defs, form) = (definitions(&a), form_of(&mut s1));
        Rig { a, t: ready(s2), direct: ready(s3), map, defs, form, _p: vec![p1, p2, p3] }
    }
}

impl Rig<Session, kxkxp::store::Project> {
    /// An EWF project is edited and synced into its kloxy copy.
    pub fn down(tag: &str) -> Self {
        let ((mut s1, p1), (mut s2, p2), (mut s3, p3)) = (session(tag, 1), session(tag, 2), session(tag, 3));
        let t = kloxy_of(&mut s2, &p2.dir().join("t.kxs"));
        let direct = kloxy_of(&mut s3, &p3.dir().join("d.kxs"));
        let map = IdMap::identity(&mut s1);
        let (defs, form) = (definitions(&t), form_of(&mut s1));
        Rig { a: s1, t: ready(t), direct: ready(direct), map, defs, form, _p: vec![p1, p2, p3] }
    }
}

/// Reads every sheet of a store.
fn ready<X: SyncStore>(mut x: X) -> X {
    for info in x.sheets() {
        x.open_sheet(info.number);
    }
    x
}

impl<S: SyncStore, T: SyncStore> Rig<S, T> {
    /// The symbol of the project named `name`, as the sync places it.
    pub fn symbol(&self, name: &str) -> Symbol {
        Symbol::Defined(self.defs.get(name).unwrap_or_else(|| panic!("no symbol {name} in the project")).clone())
    }

    /// Lets the sync place `symbol`, a symbol the project did not have when the rig was made.
    pub fn know(&mut self, symbol: &Symbol) {
        if let Symbol::Defined(d) = symbol {
            self.defs.insert(d.name.clone(), d.clone());
        }
    }

    /// The form a new sheet is made on.
    pub fn form(&self) -> Arc<FormDef> {
        self.form.clone()
    }

    /// The id of the sheet of `page` in the edited store.
    pub fn sheet(&mut self, page: i64) -> SheetId {
        self.a.open_sheet(page).expect("the sheet")
    }

    /// An operation on the edited store and on the direct one; both answer the same.
    pub fn step(&mut self, edit: Edit) -> Vec<ElementId> {
        let (x, y) = (self.a.apply(&edit), self.direct.apply(&edit));
        assert_eq!(x, y, "answer to {edit:?}");
        x.map(|a| a.new).unwrap_or_default()
    }

    /// An operation that may be refused, on the edited store and on the direct one; both answer the same. Did it run?
    pub fn try_step(&mut self, edit: &Edit) -> bool {
        let (x, y) = (self.a.apply(edit), self.direct.apply(edit));
        // stores word a refusal differently: only that both refuse is the same answer
        assert!(x.is_ok() == y.is_ok() && (x.is_err() || x == y), "answer to {edit:?}: {x:?} / {y:?}");
        x.is_ok()
    }

    /// The names of the symbols of the project.
    pub fn symbol_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.defs.keys().cloned().collect();
        v.sort();
        v
    }

    /// A book operation on both; the sheet it makes is the same.
    pub fn step_book(&mut self, edit: SheetEdit) -> Option<SheetId> {
        let (x, y) = (self.a.apply_sheet(&edit), self.direct.apply_sheet(&edit));
        assert_eq!(x, y, "answer to {edit:?}");
        x.unwrap()
    }

    /// Syncs the edited store into the target.
    pub fn run(&mut self) -> Report {
        let map = std::mem::take(&mut self.map);
        let opts = Options::new().with_symbols(|n| self.defs.get(n).cloned().map(Symbol::Defined)).with_form(self.form.clone());
        let (map, report) = sync(&mut self.a, &mut self.t, map, &opts);
        self.map = map;
        report
    }

    /// Syncs the edited store into the target and checks what must hold: no refusal, nothing left over, and the target
    /// reads like the direct one.
    pub fn sync(&mut self) -> Report {
        let report = self.run();
        assert!(report.refused.is_empty(), "refused: {:#?}", report.refused);
        assert!(
            report.remaining.is_empty(),
            "left over:
{}",
            report.remaining.iter().map(|d| format!("{:?} {d}", d.kind)).collect::<Vec<_>>().join(
                "
"
            )
        );
        let left = differences(&mut self.direct, &mut self.t, &self.map);
        assert!(
            left.is_empty(),
            "the target differs from the direct store:
{}",
            left.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(
                "
"
            )
        );
        let (x, y) = (digest(&mut self.t), digest(&mut self.direct));
        assert_eq!(x, y, "the synced store reads as the direct one");
        report
    }
}

fn r(x: f64) -> String {
    format!("{:.1}", (x * 10.0).round() / 10.0 + 0.0)
}

fn pt(p: kxmodel::P) -> String {
    format!("({},{})", r(p[0]), r(p[1]))
}

/// What the sheets show, without ids and without the places of device texts: one list per sheet number.
pub(super) fn digest<X: Schematic>(x: &mut X) -> Vec<(i64, Vec<String>)> {
    let mut out = Vec::new();
    for info in x.sheets() {
        let Some(id) = x.open_sheet(info.number) else { continue };
        let Some(m) = x.sheet(id) else { continue };
        let mut v: Vec<String> = Vec::new();
        for d in &m.devices {
            let pins: Vec<String> = d.pins.iter().map(|p| format!("{}@{}", p.name, pt(p.at))).collect();
            let texts: Vec<String> = d.texts.iter().map(|t| format!("{:?}={:?}", t.field, t.text)).collect();
            v.push(format!("device {} {} at {} article {:?} pins {pins:?} texts {texts:?}", d.symbol_name, d.tag(), pt(d.at), d.article));
        }
        for w in &m.wires {
            let (a, b) = if (w.a[0], w.a[1]) <= (w.b[0], w.b[1]) { (w.a, w.b) } else { (w.b, w.a) };
            v.push(format!("wire {}-{} width {}", pt(a), pt(b), r(w.width)));
        }
        v.extend(m.junctions.iter().map(|j| format!("junction {}", pt(j.at))));
        v.extend(m.texts.iter().map(|t| format!("text {:?} at {} size {} bold {}", t.text, pt(t.at), r(t.size), t.bold)));
        v.extend(m.graphics.iter().map(|g| format!("graphic {} at {} frame {:?}", g.symbol_name, pt(g.at), g.frame.map(|b| b.map(r)))));
        v.extend(m.shapes.iter().map(|s| format!("shape {:?} {:?} {:?}", s.kind, s.bbox.map(|b| b.map(r)), s.ends.map(|(a, b)| (pt(a), pt(b))))));
        v.sort();
        out.push((info.number, v));
    }
    out
}

/// The document bytes of every sheet of an EWF project, by number.
pub(super) fn bytes(s: &mut Session) -> Vec<(i64, Vec<u8>)> {
    let pages = s.page_nums();
    pages.into_iter().map(|p| (p, s.ensure_loaded(p).ok().and_then(|_| s.doc(p)).map(|d| d.to_bytes()).unwrap_or_default())).collect()
}
