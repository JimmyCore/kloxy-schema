//! Objects of the project file that no sheet draws, edited from the app and its lists: project articles (spare parts,
//! glands, small material) and data points. Every change is one undo step of the project file, for an EWF and a kloxy
//! schematic alike.

use crate::docs::listtable::CellsOut;
use crate::workspace::Document;
use kxdocs::lists::{CellRefusal, CellSet};
use kxproject::{DataPoint, Edit, Object, ObjectId, ObjectKind, ObjectRef, Project, ProjectArticle};

impl Document {
    /// Puts a project article: a new one for `id` none, else it replaces that one. Gives its id and the message.
    pub fn project_article_put(&mut self, id: Option<ObjectId>, a: ProjectArticle) -> Result<(ObjectId, String), String> {
        let what = if a.article.trim().is_empty() { a.text.trim().to_string() } else { a.article.trim().to_string() };
        let done = if id.is_some() { "geändert" } else { "angelegt" };
        self.put_object(id, Object::ProjectArticle(a), format!("Projektartikel {what} {done}."))
    }

    /// Puts a data point: a new one for `id` none, else it replaces that one. Number 0 takes the next free number of its
    /// aggregate and function. Gives its id and the message.
    pub fn data_point_put(&mut self, id: Option<ObjectId>, mut d: DataPoint) -> Result<(ObjectId, String), String> {
        let link = self.project.as_ref().ok_or(NO_PROJECT)?;
        if d.number == 0 {
            d.number = next_number(&link.project, &d, id);
        }
        let plant = link.project.objects().plants.get(d.plant).map(|p| p.code.clone()).unwrap_or_default();
        let done = if id.is_some() { "geändert" } else { "angelegt" };
        let message = format!("Datenpunkt {} {done}.", d.key(&plant));
        self.put_object(id, Object::DataPoint(d), message)
    }

    /// Adds project articles and data points in one undo step; a data point with number 0 takes the next free number of
    /// its aggregate and function. Nothing is added when one is refused. Gives the new ids and the message.
    pub fn project_objects_add(&mut self, objects: Vec<Object>) -> Result<(Vec<ObjectId>, String), String> {
        if objects.iter().any(|o| !matches!(o.kind(), ObjectKind::ProjectArticle | ObjectKind::DataPoint)) {
            return Err("Hier entstehen nur Projektartikel und Datenpunkte.".into());
        }
        self.proposal.project_guard()?;
        let mut made = Vec::new();
        let message = self.project_commit(|p| {
            let mut deltas = Vec::new();
            let mut names = Vec::new();
            for mut o in objects {
                if let Object::DataPoint(d) = &mut o {
                    if d.number == 0 {
                        d.number = next_number(p, d, None);
                    }
                }
                let a = p.apply(&Edit::Add(o)).map_err(|e| e.to_string())?;
                let id = a.new.ok_or("Das Objekt wurde nicht angelegt.")?;
                names.push(p.label(id));
                made.push(id);
                deltas.push(a.delta);
            }
            Ok((deltas, format!("Angelegt: {}.", names.join(", "))))
        })?;
        Ok((made, message))
    }

    /// Removes project articles and data points in one undo step.
    pub fn project_objects_remove(&mut self, ids: &[ObjectId]) -> Result<String, String> {
        if let Some(id) = ids.iter().find(|i| !matches!(i.kind(), ObjectKind::ProjectArticle | ObjectKind::DataPoint)) {
            return Err(format!("{} ist kein Projektartikel und kein Datenpunkt.", id.code()));
        }
        self.proposal.project_guard()?;
        let n = ids.len();
        self.project_commit(|p| {
            let mut deltas = Vec::new();
            for id in ids {
                deltas.push(p.apply(&Edit::Remove(*id)).map_err(|e| e.to_string())?.delta);
            }
            Ok((deltas, if n == 1 { "1 Objekt gelöscht.".into() } else { format!("{n} Objekte gelöscht.") }))
        })
    }

    /// Cells of a list on objects of the project file, in one undo step. A cell of a row without such an object is
    /// refused; when one is refused nothing changes, with `valid_only` the others are set.
    pub(crate) fn project_cells(&mut self, cells: &[CellSet], valid_only: bool) -> Result<CellsOut, String> {
        self.proposal.project_guard()?;
        let link = self.project.as_ref().ok_or(NO_PROJECT)?;
        let mut objects: Vec<(ObjectId, Object)> = Vec::new();
        let mut refused = Vec::new();
        let mut set = 0usize;
        for (index, c) in cells.iter().enumerate() {
            let mut next = objects.clone();
            match plan_cell(&link.project, c, &mut next) {
                Ok(()) => {
                    objects = next;
                    set += 1;
                }
                Err(reason) => refused.push(CellRefusal { index, reason }),
            }
        }
        if set == 0 || !(refused.is_empty() || valid_only) {
            let message = match refused.len() {
                0 => "Nichts zu setzen.".to_string(),
                1 => format!("{} Nichts geändert.", refused[0].reason),
                n => format!("{n} Zellen lassen sich nicht setzen. Nichts geändert."),
            };
            return Ok(CellsOut { message, set: 0, refused });
        }
        let msg = match cells {
            [one] => format!("{} bei {} {} auf „{}“ gesetzt.", one.field.label(), objects.len(), if objects.len() == 1 { "Objekt" } else { "Objekten" }, one.value.trim()),
            _ => format!("{set} Zellen gesetzt."),
        };
        self.project_commit(|p| {
            let mut deltas = Vec::new();
            for (id, o) in objects {
                deltas.push(p.apply(&Edit::Set(id, o)).map_err(|e| e.to_string())?.delta);
            }
            Ok((deltas, msg))
        })
        .map(|msg| {
            let message = if refused.is_empty() { msg } else { format!("{msg} {} übersprungen.", refused.len()) };
            CellsOut { message, set, refused }
        })
    }

    /// The plants of the project file by their code.
    pub(crate) fn project_plants(&self) -> Result<std::collections::HashMap<String, kxproject::Id<kxproject::Plant>>, String> {
        let link = self.project.as_ref().ok_or(NO_PROJECT)?;
        Ok(link.project.objects().plants.iter().map(|(id, p)| (p.code.clone(), id)).collect())
    }

    /// A new object or one replaced, as one undo step.
    fn put_object(&mut self, id: Option<ObjectId>, o: Object, message: String) -> Result<(ObjectId, String), String> {
        self.proposal.project_guard()?;
        let mut made = id;
        let message = self.project_commit(|p| {
            let edit = match id {
                Some(id) => Edit::Set(id, o),
                None => Edit::Add(o),
            };
            let a = p.apply(&edit).map_err(|e| e.to_string())?;
            made = made.or(a.new);
            Ok((vec![a.delta], message))
        })?;
        Ok((made.ok_or("Das Objekt wurde nicht angelegt.")?, message))
    }
}

/// Why there is no project file to keep the object in. German, for the user.
const NO_PROJECT: &str = "Das Schema gehört zu keinem Projekt: Projektartikel und Datenpunkte stehen in der Projektdatei.";

/// Writes one cell into the objects of its row, taken from `p` the first time.
fn plan_cell(p: &Project, c: &CellSet, objects: &mut Vec<(ObjectId, Object)>) -> Result<(), String> {
    let key = c.field.project_key().ok_or_else(|| format!("{}: diese Spalte steht nicht in der Projektdatei.", c.field.label()))?;
    if c.objects.is_empty() {
        return Err(format!("{}: diese Zeile ist nur gezeichnet; nur Datenpunkte und Artikel des Projekts lassen sich hier ändern.", c.field.label()));
    }
    for id in &c.objects {
        let at = match objects.iter().position(|(i, _)| i == id) {
            Some(at) => at,
            None => {
                let o = match p.objects().get(*id) {
                    Some(ObjectRef::ProjectArticle(a)) => Object::ProjectArticle(a.clone()),
                    Some(ObjectRef::DataPoint(d)) => Object::DataPoint(d.clone()),
                    Some(_) => return Err(format!("{}: diese Zeile ist kein Projektartikel und kein Datenpunkt.", c.field.label())),
                    None => return Err("Dieses Objekt gibt es nicht (mehr).".into()),
                };
                objects.push((*id, o));
                objects.len() - 1
            }
        };
        match &mut objects[at].1 {
            Object::ProjectArticle(a) => a.set(key, &c.value)?,
            Object::DataPoint(d) => d.set(key, &c.value)?,
            _ => return Err(format!("{}: diese Zeile ist kein Projektartikel und kein Datenpunkt.", c.field.label())),
        }
    }
    Ok(())
}

/// The next free number of the aggregate and function of `d` in its plant; `except` does not count.
fn next_number(p: &Project, d: &DataPoint, except: Option<ObjectId>) -> u32 {
    let taken = p.objects().data_points.iter().filter(|(i, x)| Some(ObjectId::from(*i)) != except && x.plant == d.plant && x.aggregate.trim() == d.aggregate.trim() && x.function == d.function);
    taken.map(|(_, x)| x.number).max().unwrap_or(0) + 1
}
