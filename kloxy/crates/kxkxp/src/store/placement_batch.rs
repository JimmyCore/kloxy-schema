//! A single-sheet placement transaction. Intermediate placements need current pins, tags and
//! geometry. Net derivation and project-wide follow-up wait for the complete drawing.
use super::*;
use std::cell::OnceCell;

struct Batch<'a> {
    id: SheetId,
    work: SheetFile,
    register: Register,
    devices: Devices,
    layout: OnceCell<Arc<Sheet>>,
    symbols: Option<&'a dyn SymbolReader>,
    insertion: TerminalInsert,
    error: Option<EditError>,
}

impl Batch<'_> {
    fn insert(&mut self, edit: &Edit) -> Result<Applied, EditError> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        if edit.sheet() != self.id {
            return Err(EditError::NoSheet(edit.sheet()));
        }
        let placing = match edit {
            Edit::Place { .. } => true,
            Edit::SetPinName { .. } | Edit::AddWires { .. } => false,
            _ => return Err(EditError::Refused("Nur Symbole, Anschlüsse und Leitungen zusammen einsetzen.".into())),
        };
        let model = if matches!(edit, Edit::AddWires { .. }) { None } else { self.sheet(self.id) };
        let (nd, nc, np) = (self.register.devices.len(), self.register.cables.len(), self.register.placements.len());
        let cx = Context { model: model.as_deref(), devices: placing.then_some(&self.devices), router: None, symbols: self.symbols, terminal_insert: self.insertion, strip_main: None };
        let from = self.work.head.next_id;
        Project::run(&mut self.work, &mut self.register, &cx, edit)?;
        if placing {
            let r = &self.register;
            let delta = model::register(&HashMap::new(), &r.devices[nd..], &r.cables[nc..], &r.placements[np..]);
            if r.mirror || !self.devices.append_new(delta) {
                self.devices = r.devices();
            }
        } else if matches!(edit, Edit::SetPinName { .. }) {
            self.devices = self.register.devices();
        }
        self.layout.take();
        let new = self.work.head.order.iter().copied().filter(|i| *i >= from).map(ElementId::from_u32).collect();
        Ok(Applied { new })
    }
}

impl Store for Batch<'_> {
    fn apply(&mut self, edit: &Edit) -> Result<Applied, EditError> {
        let result = self.insert(edit);
        if let Err(e) = &result {
            self.error = Some(e.clone());
        }
        result
    }
    fn sheet(&self, sheet: SheetId) -> Option<Arc<Sheet>> {
        (sheet == self.id).then(|| self.layout.get_or_init(|| Arc::new(model::layout(&self.work))).clone())
    }
}

impl Project {
    /// An error in any placement cancels the batch even if a builder discards its result.
    pub fn placement_batch<T>(&mut self, id: SheetId, draw: impl FnOnce(&mut dyn Store) -> T) -> Result<T, EditError> {
        let (f, data) = self.folder.sheet_and_data(id.as_u32()).map_err(|_| EditError::NoSheet(id))?;
        let mut batch = Batch {
            id,
            work: f.clone(),
            register: Register::of(data),
            devices: model::devices(data),
            layout: OnceCell::new(),
            symbols: self.symbols.as_deref(),
            insertion: self.terminal_insert,
            error: None,
        };
        let value = draw(&mut batch);
        if let Some(e) = batch.error {
            return Err(e);
        }
        *f = batch.work;
        self.commit_register(id.as_u32(), batch.register);
        self.reads.batch(id);
        Ok(value)
    }
}
