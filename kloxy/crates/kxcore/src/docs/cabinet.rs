//! Cabinet views in the workspace: adding, updating and moving as undo steps, and the commands `cab.new`, `cab.update`,
//! `cab.move`. The views themselves are `kxdocs::cabinet`.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxdocs::cabinet::{self as cab, clean_ort, CabGeo, CabHit, CabTarget, CabinetOut, CabinetOverview, HousingInfo, MovePlan, MoveReq};

impl Workspace {
    fn cab_guard(&self) -> Result<(), String> {
        let s = self.doc.session.as_ref().ok_or("Kein Schema geöffnet.")?;
        if s.project().is_none() {
            return Err(cab::NOT_A_PROJECT.into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        Ok(())
    }

    /// Adds the cabinet view for `ort`: new sheet `num` (default: the next free number) with housing `housing` (symbol
    /// id), rails and ducts; the devices of the place go onto the rails. One undo step.
    pub fn cabinet_add(&mut self, ort: &str, housing: &str, num: Option<i64>, title: Option<&str>) -> Result<CabinetOut, String> {
        self.cab_guard()?;
        let ort = clean_ort(ort);
        if ort.is_empty() {
            return Err("Der Ort (+…) fehlt.".into());
        }
        if self.doc.cabinet_page(&ort).is_some() {
            return Err(format!("Für +{ort} gibt es schon eine Schaltschrank-Ansicht."));
        }
        let info = self.doc.book.find(housing).ok_or_else(|| format!("Gehäuse „{housing}“ gibt es nicht."))?;
        if info.kind.trim() != "MCom_A" {
            return Err(format!("„{}“ ist kein Schaltschrank-Gehäuse.", info.name));
        }
        let sym = self.doc.book.symbol(&info.path).ok_or_else(|| format!("Gehäuse „{}“ konnte nicht gelesen werden.", info.name))?;
        let form = self.doc.default_form().ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
        let num = num.unwrap_or_else(|| self.doc.next_page_num());
        let title = title.map(str::trim).filter(|t| !t.is_empty()).unwrap_or("Schaltkasten").to_string();
        self.doc.checkpoint();
        let r = self.doc.session.as_mut().expect("schema open: cab_guard above").add_cabinet_view(num, &form, &title, &ort, &sym);
        match r {
            Ok(u) => {
                self.doc.touch_all();
                self.view.clear_selection();
                let ch = self.doc.page_nums();
                Ok(self.doc.cab_out(cab::added_message(&ort, num, &u), ch, Some(num)))
            }
            Err(e) => {
                self.rollback();
                Err(e)
            }
        }
    }

    /// Updates the cabinet: missing devices of the places (`ort`, default all views) go onto the rails. If nothing
    /// changes, no undo step stays.
    pub fn cabinet_update(&mut self, ort: Option<&str>) -> Result<CabinetOut, String> {
        self.cab_guard()?;
        let orts = match ort.map(clean_ort).filter(|o| !o.is_empty()) {
            Some(o) => vec![o],
            None => self.doc.session.as_mut().expect("schema open: cab_guard above").cabinet_orts(),
        };
        if orts.is_empty() {
            return Err("Das Projekt hat keine Schaltschrank-Ansicht (Blatt „Schaltkasten“).".into());
        }
        self.doc.checkpoint();
        match cab::update(self.doc.session.as_mut().expect("schema open: cab_guard above"), &orts) {
            Ok((0, msg)) => {
                self.doc.drop_checkpoint();
                Ok(self.doc.cab_out(msg, vec![], None))
            }
            Ok((_, msg)) => {
                self.doc.touch_all();
                let ch = self.doc.page_nums();
                Ok(self.doc.cab_out(msg, ch, None))
            }
            Err(e) => {
                self.rollback();
                Err(e)
            }
        }
    }

    /// Moves a device to another position or rail. One undo step.
    pub fn cabinet_move(&mut self, req: &MoveReq) -> Result<CabinetOut, String> {
        self.cab_guard()?;
        let ort = clean_ort(&req.ort);
        let mv = req.mv()?;
        let tag = cab::tag_of(self.doc.session.as_mut().expect("schema open: cab_guard above"), &ort, req.sym);
        let page = self.doc.cabinet_page(&ort);
        self.doc.checkpoint();
        match self.doc.session.as_mut().expect("schema open: cab_guard above").move_cabinet_device(&ort, req.sym, mv) {
            Ok(()) => {
                self.doc.touch_all();
                let ch = page.map(|p| vec![p]).unwrap_or_else(|| self.doc.page_nums());
                Ok(self.doc.cab_out(cab::moved_message(&tag, mv), ch, None))
            }
            Err(e) => {
                self.rollback();
                Err(e)
            }
        }
    }

    /// Preview of the rails after a move; changes nothing.
    pub fn cabinet_plan_move(&mut self, req: &MoveReq) -> MovePlan {
        if let Err(e) = self.cab_guard() {
            return MovePlan { ok: false, error: e, tag: String::new(), from_rail: 0, to_rail: 0, position: 0, same: false, overfull: false, rails: vec![] };
        }
        cab::plan_move(self.doc.session.as_mut().expect("schema open: cab_guard above"), req)
    }
}

impl Document {
    /// Device of the cabinet view under a point of the sheet.
    pub fn cabinet_hit(&self, page: i64, x: f64, y: f64) -> Option<CabHit> {
        cab::device_at(&self.cabinet_geometry(page), [x, y])
    }

    /// Where the device `master` of the view `ort` would drop when released at (x, y).
    pub fn cabinet_target(&self, page: i64, ort: &str, master: kxmodel::PlacementId, x: f64, y: f64) -> Option<CabTarget> {
        let ort = clean_ort(ort);
        let geo = self.cabinet_geometry(page);
        cab::target_at(geo.iter().find(|g| g.ort == ort)?, master, [x, y])
    }

    /// Sheet that carries the view of the place.
    pub fn cabinet_page(&self, ort: &str) -> Option<i64> {
        cab::page_of(self.session.as_ref()?, ort)
    }

    /// Housings (symbols of kind `MCom_A`) of the libraries.
    pub fn cabinet_housings(&mut self) -> Vec<HousingInfo> {
        self.book.index().iter().filter(|s| s.kind.trim() == "MCom_A").map(|s| HousingInfo { id: s.id.clone(), name: s.name.clone(), group: s.group.clone() }).collect()
    }

    /// Rails and devices of a sheet in sheet points (for dragging with the mouse).
    pub fn cabinet_geometry(&self, page: i64) -> Vec<CabGeo> {
        self.session.as_ref().map(|s| cab::geometry(s, page)).unwrap_or_default()
    }

    /// Places of the views, their rails and the places without a view.
    pub fn cabinet_overview(&mut self) -> CabinetOverview {
        let form_ok = self.default_form().is_some();
        match self.session.as_mut() {
            Some(s) => cab::overview(s, form_ok),
            None => CabinetOverview { is_project: false, views: vec![], free_orts: vec![], form_ok: false },
        }
    }

    fn cab_out(&mut self, message: impl Into<String>, changed: Vec<i64>, page: Option<i64>) -> CabinetOut {
        CabinetOut { message: message.into(), changed, page, overview: self.cabinet_overview() }
    }
}

// ================================================================== commands

fn cab_result(w: &mut Workspace, r: Result<CabinetOut, String>) -> CommandOut {
    match r {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `cab.new` (add a cabinet view): `ort=3E2;gehaeuse=<symbol id>;blatt=<no>;titel=<text>`. Without a housing the
/// command takes the only one or lists the choice.
pub fn cab_new(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let ort = get(&args, &["ort", "schrank"]).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.as_str())).unwrap_or("").to_string();
    let num = match get(&args, &["blatt", "nr", "num"]).map(|v| v.parse::<i64>()) {
        Some(Ok(n)) => Some(n),
        Some(Err(_)) => return out(w, false, "Blatt: eine Zahl.", vec![]),
        None => None,
    };
    let housing = match get(&args, &["gehaeuse", "gehäuse", "housing"]) {
        Some(h) => h.to_string(),
        None => {
            let list = w.doc.cabinet_housings();
            match list.as_slice() {
                [one] => one.id.clone(),
                [] => return out(w, false, "Keine Gehäuse-Symbole in den Bibliotheken gefunden.", vec![]),
                many => {
                    let names: Vec<String> = many.iter().take(8).map(|h| format!("{} ({})", h.name, h.id)).collect();
                    return out(w, false, format!("Gehäuse wählen (gehaeuse=<Id>): {}.", names.join(", ")), vec![]);
                }
            }
        }
    };
    let r = w.cabinet_add(&ort, &housing, num, get(&args, &["titel", "title"]));
    cab_result(w, r)
}

/// `cab.update` (update the cabinet): `ort=<place>` (default: all views).
pub fn cab_update(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let ort = get(&args, &["ort", "schrank"]).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.as_str())).map(str::to_string);
    let r = w.cabinet_update(ort.as_deref());
    cab_result(w, r)
}

/// `cab.move` (move a device in the cabinet): `ort=3E2;geraet=<no>;links` | `rechts` | `schiene=<n>` (to the end,
/// from 1) | `schiene=<n>;platz=<i>` (as the i-th device, from 1). `geraet` is the device number or the tag.
pub fn cab_move(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let ort = match get(&args, &["ort", "schrank"]) {
        Some(o) => clean_ort(o),
        None => match w.doc.cabinet_overview().views.as_slice() {
            [one] => one.ort.clone(),
            _ => return out(w, false, "Welcher Schrank? (ort=<Ort>)", vec![]),
        },
    };
    let Some(dev) = get(&args, &["geraet", "gerät", "sym", "kennzeichen"]) else { return out(w, false, "Welches Gerät? (geraet=<Nr oder Kennzeichen>)", vec![]) };
    let sym = match dev.parse::<kxmodel::PlacementId>() {
        Ok(n) => n,
        Err(_) => {
            let want = dev.trim().trim_start_matches(['-', '=', '+']).to_lowercase();
            let hit = w
                .doc
                .session
                .as_mut()
                .and_then(|s| s.cabinet_layout(&ort).ok())
                .and_then(|rails| rails.into_iter().flat_map(|r| r.groups).find(|g| g.tag.trim_start_matches(['-', '=', '+']).to_lowercase() == want));
            match hit {
                Some(g) => g.sym,
                None => return out(w, false, format!("Gerät „{dev}“ steht nicht auf den Schienen von +{ort}."), vec![]),
            }
        }
    };
    let nat = |k: &[&str]| -> Result<Option<usize>, String> {
        match get(&args, k).map(|v| v.parse::<usize>()) {
            Some(Ok(n)) if n >= 1 => Ok(Some(n - 1)),
            Some(_) => Err("Schiene und Platz zählen ab 1.".into()),
            None => Ok(None),
        }
    };
    let (rail, place) = match (nat(&["schiene", "rail"]), nat(&["platz", "stelle", "index"])) {
        (Ok(r), Ok(p)) => (r, p),
        (Err(e), _) | (_, Err(e)) => return out(w, false, e, vec![]),
    };
    let bare = |n: &str| args.iter().any(|(k, v)| k.is_empty() && v.eq_ignore_ascii_case(n));
    let (mode, rail, index) = if bare("links") || get(&args, &["richtung"]).map(|v| v.eq_ignore_ascii_case("links")).unwrap_or(false) {
        ("left", 0, 0)
    } else if bare("rechts") || get(&args, &["richtung"]).map(|v| v.eq_ignore_ascii_case("rechts")).unwrap_or(false) {
        ("right", 0, 0)
    } else {
        match (rail, place) {
            (Some(r), Some(p)) => ("at", r, p),
            (Some(r), None) => ("rail", r, 0),
            _ => return out(w, false, "Wohin? links, rechts oder schiene=<n> (dazu platz=<i>).", vec![]),
        }
    };
    let r = w.cabinet_move(&MoveReq { ort, sym, mode: mode.into(), rail, index });
    cab_result(w, r)
}
