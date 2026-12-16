//! Making one store of a project equal to another by operations.
//!
//! The two stores hold the same schematic in two formats (a kloxy project and its EWF original). [`sync`] reads the
//! models of the source and applies operations ([`kxmodel::edit::Edit`], [`kxmodel::edit::SheetEdit`]) to the target
//! until its sheets, register and book read like the source. Ids differ between the stores, so the elements are
//! paired in an [`IdMap`]; what the sync creates in the target is paired in it too.
//!
//! Nothing here knows a file format: both stores are reached through [`kxmodel::edit`] only. What a store cannot take
//! (an attribute, a number of a sheet, a drawing kind) stays in [`Report::remaining`]; what a store refused stays in
//! [`Report::refused`]. Nothing is dropped unseen: after the operations the two are compared once more and every
//! difference left is listed.

mod book;
mod cabinets;
mod compare;
mod idmap;
mod look;
mod pair;
mod register;
mod sheet;

pub use compare::{differences, Difference, DifferenceKind};
pub use idmap::{IdMap, Pairs, SheetLink};
pub use pair::{fingerprints, rematch};

use kxmodel::edit::{Appearance, Applied, Edit, EditError, FormDef, Looks, Schematic, Symbol};
use kxmodel::{ElementId, SheetId};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// How each element of a sheet draws.
type Looked = HashMap<ElementId, Appearance>;

/// A store the sync reads from or writes to: its operations, its book and how it draws.
pub trait SyncStore: Schematic + Looks {}

impl<T: Schematic + Looks + ?Sized> SyncStore for T {}

/// Finds the symbol to place for a symbol name.
type FindSymbol<'a> = Box<dyn Fn(&str) -> Option<Symbol> + 'a>;

/// What the sync needs besides the two stores.
#[derive(Default)]
pub struct Options<'a> {
    symbols: Option<FindSymbol<'a>>,
    form: Option<Arc<FormDef>>,
    scope: Option<Scope>,
}

/// The sheets a sync is limited to: the rest of both stores is left as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    /// sheets of the source that are made equal in the target (added there when it has no counterpart)
    pub take: Vec<SheetId>,
    /// sheets of the target that are deleted when the source has no counterpart
    pub drop: Vec<SheetId>,
}

impl<'a> Options<'a> {
    /// Symbols are placed by their name in the libraries of the target.
    pub fn new() -> Options<'a> {
        Options::default()
    }

    /// Finds the symbol to place for a symbol name, e.g. its definition kept with the source; a name it does not know
    /// is placed by name.
    pub fn with_symbols(mut self, find: impl Fn(&str) -> Option<Symbol> + 'a) -> Self {
        self.symbols = Some(Box::new(find));
        self
    }

    /// The form a sheet that is new in the target is made on.
    pub fn with_form(mut self, form: Arc<FormDef>) -> Self {
        self.form = Some(form);
        self
    }

    /// Limits the sync to the sheets of `scope`.
    pub fn with_scope(mut self, scope: Scope) -> Self {
        self.scope = Some(scope);
        self
    }

    /// May the sheet of the source be synced?
    pub(crate) fn takes(&self, source: SheetId) -> bool {
        self.scope.as_ref().is_none_or(|s| s.take.contains(&source))
    }

    /// May the sheet of the target be deleted when the source has no counterpart?
    pub(crate) fn drops(&self, target: SheetId) -> bool {
        self.scope.as_ref().is_none_or(|s| s.drop.contains(&target))
    }

    fn symbol(&self, name: &str) -> Symbol {
        self.symbols.as_ref().and_then(|f| f(name)).unwrap_or_else(|| Symbol::Named(name.to_string()))
    }
}

/// What the sync did, counted per operation (a device, a wire piece, a text counts once).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// every operation applied to the target
    pub operations: usize,
    pub deleted: usize,
    pub created: usize,
    pub moved: usize,
    pub turned: usize,
    /// looks and geometry changed in place
    pub restyled: usize,
    /// texts, tags, articles and pin names set
    pub texts: usize,
    /// devices joined to their main symbol or device
    pub linked: usize,
    /// elements the target could not change in place: deleted and made again
    pub recreated: usize,
    pub reordered: usize,
    pub sheets_added: usize,
    pub sheets_deleted: usize,
    pub heads: usize,
    /// operations that locked or unlocked elements
    pub locks: usize,
}

/// An operation the target refused, with its answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    /// the sheet of the target the operation was for
    pub sheet: Option<SheetId>,
    /// the operation, shortened
    pub edit: String,
    pub error: EditError,
}

/// The result of a sync.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub counts: Counts,
    /// the sheets of the target an operation was applied to, in the order they were first touched
    pub touched: Vec<SheetId>,
    pub refused: Vec<Refusal>,
    /// what still differs after the operations: what the operations of the target cannot express
    pub remaining: Vec<Difference>,
}

impl Report {
    /// Does the target read like the source now?
    pub fn is_exact(&self) -> bool {
        self.remaining.is_empty()
    }
}

/// What an applied operation counts as.
#[derive(Clone, Copy)]
pub(crate) enum Tally {
    Delete,
    Create,
    Move,
    Turn,
    Restyle,
    Text,
    Link,
    Recreate,
    Reorder,
    SheetAdd,
    SheetDelete,
    Head,
    Lock,
    Other,
}

/// The target while it is changed: the operations applied and what came of them.
pub(crate) struct Run<'a, T: SyncStore> {
    pub t: &'a mut T,
    pub o: &'a Options<'a>,
    pub r: Report,
    /// a break point was made or deleted: the pairs of break points are made again at the end
    pub breaks: bool,
    /// the looks of a target sheet, read once per state: the number of operations applied when they were read
    looks: Option<(SheetId, usize, Arc<Looked>)>,
}

impl<T: SyncStore> Run<'_, T> {
    /// How the target's sheet draws now. Reading every look of a sheet costs; it is read again only after an operation.
    pub fn looks(&mut self, sheet: SheetId) -> Arc<Looked> {
        let ops = self.r.counts.operations;
        match &self.looks {
            Some((s, n, m)) if *s == sheet && *n == ops => m.clone(),
            _ => {
                let m = Arc::new(self.t.appearances(sheet));
                self.looks = Some((sheet, ops, m.clone()));
                m
            }
        }
    }

    fn done(&mut self, tally: Tally, sheet: Option<SheetId>) {
        let c = &mut self.r.counts;
        c.operations += 1;
        match tally {
            Tally::Delete => c.deleted += 1,
            Tally::Create => c.created += 1,
            Tally::Move => c.moved += 1,
            Tally::Turn => c.turned += 1,
            Tally::Restyle => c.restyled += 1,
            Tally::Text => c.texts += 1,
            Tally::Link => c.linked += 1,
            Tally::Recreate => c.recreated += 1,
            Tally::Reorder => c.reordered += 1,
            Tally::SheetAdd => c.sheets_added += 1,
            Tally::SheetDelete => c.sheets_deleted += 1,
            Tally::Head => c.heads += 1,
            Tally::Lock => c.locks += 1,
            Tally::Other => {}
        }
        if let Some(s) = sheet.filter(|s| !self.r.touched.contains(s)) {
            self.r.touched.push(s);
        }
    }

    /// Applies an operation to the target without keeping a refusal: for what has another way when it is refused.
    pub fn try_apply(&mut self, tally: Tally, edit: &Edit) -> Result<Applied, EditError> {
        let applied = self.t.apply(edit)?;
        self.done(tally, Some(edit.sheet()));
        Ok(applied)
    }

    /// Keeps the refusal of an operation in the report.
    pub fn refused(&mut self, edit: &Edit, error: EditError) {
        let mut label = format!("{edit:?}");
        label.truncate(label.char_indices().nth(160).map_or(label.len(), |(i, _)| i));
        self.r.refused.push(Refusal { sheet: Some(edit.sheet()), edit: label, error });
    }

    /// Applies an operation to the target; a refusal is kept in the report.
    pub fn apply(&mut self, tally: Tally, edit: Edit) -> Option<Applied> {
        match self.try_apply(tally, &edit) {
            Ok(a) => Some(a),
            Err(error) => {
                self.refused(&edit, error);
                None
            }
        }
    }

    /// Applies an operation on the book of the target.
    pub fn apply_sheet(&mut self, tally: Tally, edit: kxmodel::edit::SheetEdit) -> Option<Option<SheetId>> {
        let sheet = match &edit {
            kxmodel::edit::SheetEdit::SetHead { sheet, .. } | kxmodel::edit::SheetEdit::Delete { sheet } => Some(*sheet),
            _ => None,
        };
        match self.t.apply_sheet(&edit) {
            Ok(a) => {
                self.done(tally, sheet);
                Some(a)
            }
            Err(error) => {
                let mut label = format!("{edit:?}");
                label.truncate(label.char_indices().nth(160).map_or(label.len(), |(i, _)| i));
                self.r.refused.push(Refusal { sheet, edit: label, error });
                None
            }
        }
    }
}

/// Makes `target` read like `source`: the book (sheets added and deleted, heads), the devices of the register, and on
/// every sheet the elements, by operations on the target. `map` says which element is which; the map returned also
/// pairs everything the sync made. A sheet that reads the same in both stores gets no operation.
pub fn sync<S: SyncStore, T: SyncStore>(source: &mut S, target: &mut T, map: IdMap, options: &Options) -> (IdMap, Report) {
    let mut map = map;
    let mut run = Run { t: target, o: options, r: Report::default(), breaks: false, looks: None };
    let pairs = book::sync_book(source, &mut run, &mut map);
    // the register is synced for the sheets in scope only
    let pages: Option<HashSet<i64>> =
        options.scope.as_ref().map(|sc| source.sheets().iter().filter(|i| source.open_sheet(i.number).is_some_and(|id| sc.take.contains(&id))).map(|i| i.number).collect());
    let pages = pages.as_ref();
    register::sync_splits(source, &mut run, &map, pages);
    register::rename_devices(source, &mut run, &map, pages);
    for p in &pairs {
        let (Some(a), la) = (source.sheet(p.source), source.appearances(p.source)) else { continue };
        let link = map.sheet_mut(p.source, p.target).clone();
        let mut link = link;
        sheet::sync_sheet(&mut run, &a, &la, &mut link, &mut map.placements);
        *map.sheet_mut(p.source, p.target) = link;
    }
    register::sync_links(source, &mut run, &map, pages);
    register::sync_channels(source, &mut run, &map, pages);
    register::sync_numbered_texts(source, &mut run, &map, pages);
    register::sync_principle(source, &mut run, &mut map, pages);
    cabinets::sync_cabinets(source, &mut run, &mut map, pages);
    if run.breaks {
        run.apply_sheet(Tally::Other, kxmodel::edit::SheetEdit::LinkBreaks);
    }
    let mut report = run.r;
    prune(&mut map, run.t);
    report.remaining = differences(source, run.t, &map);
    if let Some(pages) = pages {
        report.remaining.retain(|d| d.sheet.is_none_or(|n| pages.contains(&n)));
    }
    (map, report)
}

/// Takes the pairs of what is no longer in the target out of the map.
fn prune<T: SyncStore>(map: &mut IdMap, target: &mut T) {
    let sheets: Vec<SheetId> = target.sheets().iter().filter_map(|i| target.open_sheet(i.number)).collect();
    map.sheets.retain(|l| sheets.contains(&l.target));
    for l in map.sheets.iter_mut() {
        let Some(m) = target.sheet(l.target) else { continue };
        l.elements.retain(|_, t| m.has(t));
    }
    let devices = target.devices();
    map.placements.retain(|_, t| devices.placement(t).is_some());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symbol_is_placed_by_name_unless_the_options_know_better() {
        let plain = Options::new();
        assert!(matches!(plain.symbol("ETR016"), Symbol::Named(n) if n == "ETR016"));
        let own = Options::new().with_symbols(|n| (n == "ETR016").then(|| Symbol::Named("OTHER".into())));
        assert!(matches!(own.symbol("ETR016"), Symbol::Named(n) if n == "OTHER"));
        assert!(matches!(own.symbol("X"), Symbol::Named(n) if n == "X"), "a name it does not know is placed by name");
    }

    #[test]
    fn a_report_is_exact_when_nothing_remains() {
        let mut r = Report::default();
        assert!(r.is_exact());
        r.remaining.push(Difference { sheet: Some(1), element: None, kind: DifferenceKind::Head, detail: "x".into() });
        assert!(!r.is_exact());
        assert_eq!(r.remaining[0].to_string(), "Blatt 1: x");
    }
}
