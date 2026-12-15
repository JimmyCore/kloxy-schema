//! The cabinet views of an EWF project as the model reads and changes them: the `Work` object of a housing on its sheet
//! (rails and ducts with the part of the list each shows), the device list (`CABINET` box of the place) and the
//! dimensions of the device types (`TYPES`).

use super::Session;
use crate::cabview::{view_of, work_lines};
use crate::raw::{Entry, Line, Record};
use kxmodel::edit::EditError;
use kxmodel::{CabSlot, CabType, CabinetEdit, CabinetRec, Cabinets};

fn refused(s: impl Into<String>) -> EditError {
    EditError::Refused(s.into())
}

/// The device list of a `CABINET` box.
fn list_of(bx: &Record) -> Vec<CabSlot> {
    bx.lines
        .iter()
        .filter(|l| l.key() == b"sym")
        .map(|l| match l.value_str().trim().parse::<i64>() {
            Ok(id) => CabSlot::Device(crate::devices::placement_id(id)),
            Err(_) => CabSlot::Break,
        })
        .collect()
}

/// Line positions of the `first` and `count` lines of the rails of a work object, in order.
fn rail_lines(o: &crate::doc::Obj) -> Vec<(usize, usize)> {
    let mut rails = Vec::new();
    let (mut in_rail, mut fl, mut cl) = (false, 0, 0);
    for (i, l) in o.rec.lines.iter().enumerate() {
        match l.key() {
            b"comp" => {
                in_rail = l.value_str().trim() == "rail";
                (fl, cl) = (0, 0);
            }
            b"end" if in_rail => {
                if fl > 0 && cl > 0 {
                    rails.push((fl, cl));
                }
                in_rail = false;
            }
            b"first" if in_rail => fl = i,
            b"count" if in_rail => cl = i,
            _ => {}
        }
    }
    rails
}

impl Session {
    /// The pages that carry a housing of a cabinet view (the housing's device record names its box).
    fn cabinet_pages(&self) -> Vec<i64> {
        let Some(p) = self.project() else { return Vec::new() };
        let mut pages: Vec<i64> =
            p.symbols().filter(|s| s.get("box").is_some()).filter_map(|s| s.get_str("pge").and_then(|g| g.trim().parse::<i64>().ok()).and_then(|g| p.page_by_index(g)).map(|pg| pg.num)).collect();
        pages.sort_by_key(|n| self.page_nums().iter().position(|x| x == n));
        pages.dedup();
        pages
    }

    /// The cabinet views of the project, in the order of their sheets, and the dimensions of the device types.
    pub fn cabinets(&mut self) -> Cabinets {
        let mut out = Cabinets::default();
        if self.project().is_none() {
            return out;
        }
        for num in self.cabinet_pages() {
            if self.ensure_loaded(num).is_err() {
                continue;
            }
            let Some(doc) = self.doc(num) else { continue };
            for o in doc.objects.iter().filter(|o| o.raw_kind() == "Work") {
                if let Some(v) = view_of(o).filter(|v| !v.place.is_empty()) {
                    out.views.push(v);
                }
            }
        }
        let Some(p) = self.project() else { return out };
        for v in &mut out.views {
            if let Some(bx) = p.main.section("CABINET").and_then(|s| s.records().find(|r| r.head_value().trim() == v.place)) {
                v.list = list_of(bx);
            }
        }
        out.types = p
            .main
            .section("TYPES")
            .map(|t| {
                t.records()
                    .filter_map(|r| {
                        let num = |k: &str| r.get_str(k).unwrap_or_default().trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
                        let (width, height) = (num("wid"), num("hig"));
                        let typ = r.get_str("typ")?.trim().to_string();
                        (width > 0.0 || height > 0.0).then(|| CabType {
                            typ,
                            width,
                            height,
                            mounting: r.get_str("mon").unwrap_or_default().trim().to_string(),
                            picture: r.get_str("sym").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        out
    }

    /// The page and the position of the work object of `place`.
    fn work_of(&mut self, place: &str) -> Option<(i64, usize)> {
        for num in self.cabinet_pages() {
            if self.ensure_loaded(num).is_err() {
                continue;
            }
            let found = self.doc(num).and_then(|d| d.objects.iter().position(|o| o.raw_kind() == "Work" && o.raw_get("ort").map(|v| v.trim() == place).unwrap_or(false)));
            if let Some(i) = found {
                return Some((num, i));
            }
        }
        None
    }

    /// Applies an operation on the cabinet views.
    pub fn apply_cabinet(&mut self, edit: &CabinetEdit) -> Result<(), EditError> {
        match edit {
            CabinetEdit::Add { rec } => self.add_cabinet(rec),
            CabinetEdit::SetList { place, list, counts } => self.set_cabinet_list(place, list, counts),
            CabinetEdit::SetType { typ } => self.set_cabinet_type(typ),
        }
    }

    /// Writes the dimensions of a device type into its record of `TYPES` (a new type gets one).
    fn set_cabinet_type(&mut self, t: &CabType) -> Result<(), EditError> {
        let p = self.project_mut().ok_or_else(|| refused("Das gibt es nur in einem Schema, nicht im Einzelblatt."))?;
        let typ = t.typ.trim();
        if typ.is_empty() {
            return Err(refused("Der Typ fehlt."));
        }
        let sec = p.main_mut().section_or_insert("TYPES", Some("KENNZEICHEN"));
        if !sec.records().any(|r| r.get_str("typ").is_some_and(|x| x.trim() == typ)) {
            let n = sec.records().count() + 1;
            let mut r = Record::new(format!("Typ {n}"));
            r.lines.push(Line::new("cnt 0"));
            r.lines.push(Line::new(format!("typ {typ}")));
            sec.entries.push(Entry::Record(r));
            sec.set_count(n);
        }
        let r = sec.records_mut().find(|r| r.get_str("typ").is_some_and(|x| x.trim() == typ)).ok_or_else(|| refused("Der Typ wurde nicht angelegt."))?;
        r.set("wid", &t.width.to_string());
        r.set("hig", &t.height.to_string());
        for (key, value) in [("mon", t.mounting.as_str()), ("sym", t.picture.as_deref().unwrap_or(""))] {
            if !value.is_empty() {
                r.set(key, value);
            }
        }
        p.mark_modified();
        Ok(())
    }

    fn add_cabinet(&mut self, rec: &CabinetRec) -> Result<(), EditError> {
        let sym = rec.housing.as_i64();
        self.project().ok_or_else(|| refused("Das gibt es nur in einem Schema, nicht im Einzelblatt."))?;
        if self.work_of(&rec.place).is_some() {
            return Err(refused(format!("Für +{} gibt es schon eine Schaltschrank-Ansicht.", rec.place)));
        }
        let p = self.project().ok_or_else(|| refused("Das gibt es nur in einem Schema, nicht im Einzelblatt."))?;
        let num = p
            .sym(sym)
            .and_then(|s| s.get_str("pge"))
            .and_then(|g| g.trim().parse::<i64>().ok())
            .and_then(|g| p.page_by_index(g))
            .map(|pg| pg.num)
            .ok_or_else(|| refused("Das Gehäuse steht auf keinem Blatt."))?;
        self.ensure_loaded(num).map_err(|e| refused(e.to_string()))?;
        let wi = self.doc(num).and_then(|d| d.objects.iter().position(|o| o.raw_kind() == "Work" && o.raw_int("sym") == Some(sym))).ok_or_else(|| refused("Das Gehäuse hat kein Work-Objekt."))?;
        // the housing symbol of the sheet gives the reference to its drawing and its kind
        let (kind, ext) = {
            let d = self.doc(num).ok_or_else(|| refused("Blatt nicht geladen"))?;
            let o = &d.objects[wi];
            let ext = o.raw_int("ext").or_else(|| d.objects.iter().find(|x| x.raw_kind() == "Symb" && x.raw_int("sym") == Some(sym)).and_then(|x| x.raw_int("ext")));
            (o.raw_get("kind").map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).unwrap_or_else(|| "MCom_A".into()), ext)
        };
        // box number = position of the new box in the CABINET section
        {
            let pr = self.project_mut().ok_or_else(|| refused("kein Projekt"))?;
            if pr.main.section("CABINET").is_none() {
                return Err(refused("Das Projekt hat keine Schaltschrank-Liste (Abschnitt CABINET)."));
            }
            let sec = pr.main_mut().section_mut("CABINET").ok_or_else(|| refused("keine Liste"))?;
            let mut r = Record::new(format!("Box {}", rec.place));
            r.lines.push(Line::new(format!("cnt {}", rec.list.len())));
            r.lines.extend(rec.list.iter().map(|s| match s {
                CabSlot::Device(id) => Line::new(format!("sym {}", id.as_i64())),
                CabSlot::Break => Line::new("sym break"),
            }));
            // a box of the place that no work object shows any more (its housing is gone) is taken over with the new list
            let old = sec.entries.iter_mut().find_map(|e| match e {
                Entry::Record(b) if b.head_value().trim() == rec.place => Some(b),
                _ => None,
            });
            match old {
                Some(b) => *b = r,
                None => sec.entries.push(Entry::Record(r)),
            }
            let n = sec.records().position(|b| b.head_value().trim() == rec.place).map_or(0, |i| i + 1);
            let count = sec.records().count();
            sec.set_count(count);
            if let Some(mut s) = pr.sym(sym).cloned() {
                s.set("box", &n.to_string());
                pr.put_sym(s);
            }
            pr.mark_modified();
        }
        let doc = self.doc_mut(num).ok_or_else(|| refused("Blatt nicht geladen"))?;
        doc.objects[wi].rec.lines = work_lines(rec, &kind, ext);
        Ok(())
    }

    fn set_cabinet_list(&mut self, place: &str, list: &[CabSlot], counts: &[usize]) -> Result<(), EditError> {
        let (page, wi) = self.work_of(place).ok_or_else(|| refused(format!("Kein Schaltschrank-Blatt für +{place} gefunden.")))?;
        let rails = rail_lines(&self.doc(page).ok_or_else(|| refused("Blatt nicht geladen"))?.objects[wi]);
        if rails.len() != counts.len() {
            return Err(refused("Die Schaltschrank-Ansicht hat nicht so viele Schienen."));
        }
        {
            let p = self.project_mut().ok_or_else(|| refused("kein Projekt"))?;
            let bx = p
                .main_mut()
                .section_mut("CABINET")
                .and_then(|s| s.records_mut().find(|r| r.head_value().trim() == place))
                .ok_or_else(|| refused(format!("Keine Schaltschrank-Liste für +{place}.")))?;
            let at = bx.lines.iter().position(|l| l.key() == b"sym").unwrap_or(bx.lines.len());
            bx.lines.retain(|l| l.key() != b"sym");
            for (k, s) in list.iter().enumerate() {
                let line = match s {
                    CabSlot::Device(id) => format!("sym {}", id.as_i64()),
                    CabSlot::Break => "sym break".to_string(),
                };
                bx.lines.insert((at + k).min(bx.lines.len()), Line::new(line));
            }
            bx.set("cnt", &list.len().to_string());
            p.mark_modified();
        }
        let doc = self.doc_mut(page).ok_or_else(|| refused("Blatt nicht geladen"))?;
        let o = &mut doc.objects[wi];
        let mut first = 1;
        for ((fl, cl), c) in rails.iter().zip(counts) {
            o.rec.lines[*fl] = Line::new(format!("first {first}"));
            o.rec.lines[*cl] = Line::new(format!("count {c}"));
            first += c;
        }
        Ok(())
    }

    /// Positions of the devices and rails of the cabinet views of a page.
    pub fn cabinet_geometry(&self, page: i64) -> Vec<crate::cabview::CabGeometry> {
        let (Some(p), Some(doc)) = (self.project(), self.doc(page)) else { return vec![] };
        if !doc.objects.iter().any(|o| o.raw_kind() == "Work") {
            return vec![];
        }
        let lookup = |id: &str| self.symbol_lookup.as_ref().and_then(|f| f(id));
        let lists = crate::lists::ProjectLists::new(p, &[]).with_symbols(&lookup);
        doc.objects.iter().filter(|o| o.raw_kind() == "Work").filter_map(|o| crate::cabview::work_layout(o, &lists)).map(|l| l.1).collect()
    }
}
