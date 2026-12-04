//! Schaltschrank-Ansicht als Kernfunktionen (Logik aus `msedit`: panels/evalui.rs, sheet/cabinetui.rs; die Fachlogik
//! liegt in `msformat::session::{cabview_new, cabview_edit, cabview_update}`).
//!
//! * **Anlegen**: neues Blatt „Schaltkasten“ mit Gehäuse, Hutschienen und Kanälen für einen Ort (`+Ort`), die Geräte
//!   des Schranks kommen auf die Schienen.
//! * **Aktualisieren**: Geräte, die zum Schrank gehören und noch nicht auf einer Schiene stehen, werden ergänzt.
//! * **Bearbeiten**: ein Gerät (mit seinen Teilgeräten) auf eine andere Stelle oder Schiene setzen. Die Reihenfolge
//!   der Schaltschrankliste ändert sich, die Bereiche der Schienen folgen.
//! * **Planer** (`cabinet_plan_move`): rechnet das Verschieben auf einem Schnappschuss durch und stellt den Zustand wieder
//!   her. Die Vorschau zeigt die Schienen danach (Belegung, Überlänge), ohne das Schema zu ändern.
//! * **Zeiger** (`cabinet_geometry`, `cabinet_hit`, `cabinet_target`): wo Geräte und Schienen auf dem Blatt stehen und wohin
//!   ein gezogenes Gerät fallen würde. Die Oberfläche braucht für das Ziehen mit der Maus nur diese drei Abfragen und
//!   `cabinet_move`.
//!
//! Alles, was das Schema ändert, ist ein Rückgängig-Schritt; bewirkt eine Änderung nichts, bleibt kein Schritt.

use crate::out::{all_pages, out};
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::workspace::Workspace;
use msformat::session::CabMove;
use serde::{Deserialize, Serialize};

fn clean_ort(s: &str) -> String {
    s.trim().trim_start_matches('+').trim().to_string()
}

// ================================================================== Daten für die Oberfläche

/// Ein Gerät (mit Teilgeräten) auf einer Schiene.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabGroupInfo {
    /// Gerätenummer des Hauptgeräts
    pub sym: i64,
    pub tag: String,
    pub typ: String,
    pub width_mm: f64,
}

/// Eine Hutschiene.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabRailInfo {
    /// ab 0
    pub index: usize,
    pub length_mm: f64,
    pub used_mm: f64,
    /// mehr Geräte als Platz
    pub over: bool,
    pub groups: Vec<CabGroupInfo>,
}

/// Eine Schaltschrank-Ansicht (ein Ort).
#[derive(Serialize, Clone, Debug)]
pub struct CabViewInfo {
    pub ort: String,
    /// Blatt mit der Ansicht (0 = nicht gefunden)
    pub page: i64,
    pub rails: Vec<CabRailInfo>,
    /// Fehler beim Lesen der Schienen (leer: gut)
    pub error: String,
}

/// Gehäuse zur Auswahl beim Anlegen.
#[derive(Serialize, Clone, Debug)]
pub struct HousingInfo {
    pub id: String,
    pub name: String,
    pub group: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct CabinetOverview {
    pub is_project: bool,
    pub views: Vec<CabViewInfo>,
    /// Orte der Blätter und Geräte, für die es noch keine Ansicht gibt (Vorschlag beim Anlegen)
    pub free_orts: Vec<String>,
    /// ein Formular für neue Blätter ist da
    pub form_ok: bool,
}

/// Ergebnis einer Änderung: Meldung, geänderte Blätter und der neue Stand.
#[derive(Serialize, Clone, Debug)]
pub struct CabinetOut {
    pub message: String,
    pub changed: Vec<i64>,
    /// Blatt der neuen Ansicht (beim Anlegen)
    pub page: Option<i64>,
    pub overview: CabinetOverview,
}

fn rail_infos(rails: Vec<msformat::session::CabRail>) -> Vec<CabRailInfo> {
    rails
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            let used = r.used_mm();
            CabRailInfo {
                index: i,
                length_mm: r.length_mm,
                used_mm: used,
                over: used > r.length_mm + 0.01,
                groups: r.groups.into_iter().map(|g| CabGroupInfo { sym: g.sym, tag: g.tag, typ: g.typ, width_mm: g.width_mm }).collect(),
            }
        })
        .collect()
}

/// Wie eine Verschiebung gemeint ist.
#[derive(Deserialize, Clone, Debug)]
pub struct MoveReq {
    pub ort: String,
    /// Gerätenummer des Geräts (oder eines seiner Teilgeräte)
    pub sym: i64,
    /// `left`, `right`, `rail` (ans Ende der Schiene `rail`) oder `at` (an Stelle `index` der Schiene `rail`)
    pub mode: String,
    #[serde(default)]
    pub rail: usize,
    #[serde(default)]
    pub index: usize,
}

impl MoveReq {
    fn mv(&self) -> Result<CabMove, String> {
        Ok(match self.mode.trim().to_lowercase().as_str() {
            "left" | "links" => CabMove::Left,
            "right" | "rechts" => CabMove::Right,
            "rail" | "schiene" | "end" | "ende" => CabMove::ToRail(self.rail),
            "at" | "platz" | "stelle" => CabMove::ToRailAt(self.rail, self.index),
            other => return Err(format!("Unbekannte Art des Verschiebens „{other}“: left, right, rail, at.")),
        })
    }
}

/// So sähen die Schienen nach dem Verschieben aus.
#[derive(Serialize, Clone, Debug)]
pub struct MovePlan {
    pub ok: bool,
    pub error: String,
    pub tag: String,
    /// Schiene vor und nach dem Verschieben (ab 0)
    pub from_rail: usize,
    pub to_rail: usize,
    /// Stelle auf der Zielschiene (ab 0)
    pub position: usize,
    /// nichts würde sich ändern
    pub same: bool,
    /// die Zielschiene wäre zu voll
    pub overfull: bool,
    pub rails: Vec<CabRailInfo>,
}

// ================================================================== Zeiger (Ziehen mit der Maus)

/// Ein Gerät (oder Teilgerät) auf dem Blatt.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabDevBox {
    pub sym: i64,
    pub master: i64,
    pub tag: String,
    /// ab 0
    pub rail: usize,
    /// `[x0, y0, x1, y1]` in Blattpunkten
    pub rect: [f64; 4],
}

/// Wo Schienen und Geräte einer Ansicht auf dem Blatt stehen.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct CabGeo {
    pub ort: String,
    pub bounds: [f64; 4],
    pub rails: Vec<[f64; 4]>,
    pub devices: Vec<CabDevBox>,
}

/// Das Gerät unter dem Zeiger.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabHit {
    pub ort: String,
    pub master: i64,
    pub tag: String,
    /// Umriss des Geräts samt Teilgeräten
    pub rect: [f64; 4],
}

/// Wohin ein gezogenes Gerät fiele.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabTarget {
    /// Schiene ab 0
    pub rail: usize,
    /// so viele andere Geräte stehen davor
    pub index: usize,
    /// x der Einfügemarke
    pub x: f64,
    /// Rahmen der Zielschiene
    pub rail_rect: [f64; 4],
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn contains(r: [f64; 4], p: [f64; 2], pad: f64) -> bool {
    p[0] >= r[0] - pad && p[0] <= r[2] + pad && p[1] >= r[1] - pad && p[1] <= r[3] + pad
}

fn group_rect(g: &CabGeo, master: i64) -> Option<[f64; 4]> {
    g.devices.iter().filter(|d| d.master == master).map(|d| d.rect).reduce(union)
}

/// Gerät (Hauptgerät) unter einem Punkt.
pub fn device_at(geo: &[CabGeo], p: [f64; 2]) -> Option<CabHit> {
    for g in geo {
        // Teilgeräte stehen neben ihrem Hauptgerät: die einzelnen Einträge prüfen
        if let Some(d) = g.devices.iter().find(|d| contains(d.rect, p, 0.5)) {
            let rect = group_rect(g, d.master).unwrap_or(d.rect);
            let tag = g.devices.iter().find(|x| x.sym == d.master).map(|x| x.tag.clone()).unwrap_or_else(|| d.tag.clone());
            return Some(CabHit { ort: g.ort.clone(), master: d.master, tag, rect });
        }
    }
    None
}

/// Schiene und Stelle zu einem Punkt: die Schiene, deren Mitte der Höhe am nächsten liegt, und wie viele andere Geräte
/// links vom Punkt stehen. `None`, wenn der Punkt zu weit von jeder Schiene entfernt liegt.
pub fn target_at(g: &CabGeo, master: i64, p: [f64; 2]) -> Option<CabTarget> {
    let (ri, r) = g.rails.iter().enumerate().min_by(|a, b| {
        let da = ((a.1[1] + a.1[3]) / 2.0 - p[1]).abs();
        let db = ((b.1[1] + b.1[3]) / 2.0 - p[1]).abs();
        da.total_cmp(&db)
    })?;
    if p[1] < r[1] - 90.0 || p[1] > r[3] + 90.0 {
        return None;
    }
    let mut groups: Vec<(i64, [f64; 4])> = Vec::new();
    for d in g.devices.iter().filter(|d| d.rail == ri && d.master != master) {
        match groups.iter_mut().find(|x| x.0 == d.master) {
            Some(x) => x.1 = union(x.1, d.rect),
            None => groups.push((d.master, d.rect)),
        }
    }
    groups.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let index = groups.iter().filter(|x| (x.1[0] + x.1[2]) / 2.0 < p[0]).count();
    let x = match groups.get(index) {
        Some(x) => x.1[0],
        None => groups.last().map(|x| x.1[2]).unwrap_or(r[0]),
    };
    Some(CabTarget { rail: ri, index, x, rail_rect: *r })
}

// ================================================================== Arbeitsbereich

impl Workspace {
    fn cab_guard(&self) -> Result<(), String> {
        if self.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Die Schaltschrank-Ansicht gibt es nur in Projekten (.ewf).".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        Ok(())
    }

    /// Blatt, das die Ansicht des Orts trägt.
    pub fn cabinet_page(&self, ort: &str) -> Option<i64> {
        let s = self.session.as_ref()?;
        let ort = clean_ort(ort);
        s.page_list().into_iter().map(|p| p.0).find(|n| s.doc(*n).map(|d| d.objects.iter().any(|o| o.kind() == "Work" && o.get("ort").map(|v| v.trim() == ort).unwrap_or(false))).unwrap_or(false))
    }

    /// Orte der Ansichten, der Schienen mit Geräten und die Gehäuse zur Auswahl.
    pub fn cabinet_overview(&mut self) -> CabinetOverview {
        let is_project = self.session.as_ref().map(|s| s.project().is_some()).unwrap_or(false);
        if !is_project {
            return CabinetOverview { is_project, views: vec![], free_orts: vec![], form_ok: false };
        }
        let orts = self.session.as_mut().map(|s| s.cabinet_orts()).unwrap_or_default();
        let mut views = Vec::new();
        for ort in &orts {
            let page = self.cabinet_page(ort).unwrap_or(0);
            let (rails, error) = match self.session.as_mut().map(|s| s.cabinet_layout(ort)) {
                Some(Ok(r)) => (rail_infos(r), String::new()),
                Some(Err(e)) => (vec![], e),
                None => (vec![], String::new()),
            };
            views.push(CabViewInfo { ort: ort.clone(), page, rails, error });
        }
        // Orte der Blätter, die noch keine Ansicht haben
        let mut free: Vec<String> = Vec::new();
        if let Some(s) = self.session.as_ref() {
            for (n, _) in s.page_list() {
                if let Some(ps) = s.page_settings(n) {
                    let o = ps.ort.trim().trim_matches('-').trim_start_matches('+').to_string();
                    if !o.is_empty() && !orts.contains(&o) && !free.contains(&o) {
                        free.push(o);
                    }
                }
            }
        }
        free.sort();
        CabinetOverview { is_project, views, free_orts: free, form_ok: self.default_form().is_some() }
    }

    /// Gehäuse (Symbole der Art `MCom_A`) der Bibliotheken.
    pub fn cabinet_housings(&mut self) -> Vec<HousingInfo> {
        self.book.index().iter().filter(|s| s.kind.trim() == "MCom_A").map(|s| HousingInfo { id: s.id.clone(), name: s.name.clone(), group: s.group.clone() }).collect()
    }

    fn cab_out(&mut self, message: impl Into<String>, changed: Vec<i64>, page: Option<i64>) -> CabinetOut {
        CabinetOut { message: message.into(), changed, page, overview: self.cabinet_overview() }
    }

    /// Schaltschrank-Ansicht für `ort` anlegen: neues Blatt `num` (Vorgabe: nächste freie Nummer) mit dem Gehäuse
    /// `housing` (Symbol-Id), Schienen und Kanälen; die Geräte des Orts kommen auf die Schienen. Ein Rückgängig-Schritt.
    pub fn cabinet_add(&mut self, ort: &str, housing: &str, num: Option<i64>, title: Option<&str>) -> Result<CabinetOut, String> {
        self.cab_guard()?;
        let ort = clean_ort(ort);
        if ort.is_empty() {
            return Err("Der Ort (+…) fehlt.".into());
        }
        if self.cabinet_page(&ort).is_some() {
            return Err(format!("Für +{ort} gibt es schon eine Schaltschrank-Ansicht."));
        }
        let info = self.book.find(housing).ok_or_else(|| format!("Gehäuse „{housing}“ gibt es nicht."))?;
        if info.kind.trim() != "MCom_A" {
            return Err(format!("„{}“ ist kein Schaltschrank-Gehäuse.", info.name));
        }
        let sym = self.book.symbol(&info.path).ok_or_else(|| format!("Gehäuse „{}“ konnte nicht gelesen werden.", info.name))?;
        let form = self.default_form().ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
        let num = num.unwrap_or_else(|| self.next_page_num());
        let title = title.map(str::trim).filter(|t| !t.is_empty()).unwrap_or("Schaltkasten").to_string();
        self.checkpoint();
        let r = self.session.as_mut().expect("Schema offen: cab_guard weiter oben").add_cabinet_view(num, &form, &title, &ort, &sym);
        match r {
            Ok(u) => {
                self.touch_all();
                self.selection.clear();
                let msg = format!("Schaltschrank-Ansicht für +{ort} als Blatt {num} angelegt, {} Geräte auf den Schienen{}.", u.added.len(), if u.too_wide.is_empty() { String::new() } else { format!(" (zu breit für die Schiene: {})", u.too_wide.join(", ")) });
                let ch = all_pages(self);
                Ok(self.cab_out(msg, ch, Some(num)))
            }
            Err(e) => {
                self.rollback();
                Err(e)
            }
        }
    }

    /// Schaltschrank aktualisieren: fehlende Geräte der Orte (`ort`, Vorgabe alle Ansichten) kommen auf die Schienen.
    /// Ändert sich nichts, bleibt kein Rückgängig-Schritt.
    pub fn cabinet_update(&mut self, ort: Option<&str>) -> Result<CabinetOut, String> {
        self.cab_guard()?;
        let orts = match ort.map(clean_ort).filter(|o| !o.is_empty()) {
            Some(o) => vec![o],
            None => self.session.as_mut().expect("Schema offen: cab_guard weiter oben").cabinet_orts(),
        };
        if orts.is_empty() {
            return Err("Das Projekt hat keine Schaltschrank-Ansicht (Blatt „Schaltkasten“).".into());
        }
        self.checkpoint();
        let mut parts: Vec<String> = Vec::new();
        let mut added = 0;
        for ort in orts {
            match self.session.as_mut().expect("Schema offen: cab_guard weiter oben").update_cabinet(&ort) {
                Ok(u) if u.added.is_empty() => parts.push(format!("+{ort}: nichts zu ergänzen")),
                Ok(u) => {
                    added += u.added.len();
                    let list: Vec<String> = u.added.iter().take(6).map(|(t, _, r)| format!("-{t} auf Schiene {r}")).collect();
                    let more = if u.added.len() > 6 { format!(" und {} weitere", u.added.len() - 6) } else { String::new() };
                    let full = if u.too_wide.is_empty() { String::new() } else { format!(" (zu breit für die Schiene: {})", u.too_wide.join(", ")) };
                    parts.push(format!("+{ort}: {}{more}{full}", list.join(", ")));
                }
                Err(e) => {
                    self.rollback();
                    return Err(e);
                }
            }
        }
        if added == 0 {
            self.drop_checkpoint();
            return Ok(self.cab_out(parts.join(", "), vec![], None));
        }
        self.touch_all();
        let ch = all_pages(self);
        Ok(self.cab_out(parts.join(", "), ch, None))
    }

    /// Gerät auf eine andere Stelle oder Schiene setzen. Ein Rückgängig-Schritt.
    pub fn cabinet_move(&mut self, req: &MoveReq) -> Result<CabinetOut, String> {
        self.cab_guard()?;
        let ort = clean_ort(&req.ort);
        let mv = req.mv()?;
        let tag = self.cab_tag_of(&ort, req.sym);
        let page = self.cabinet_page(&ort);
        self.checkpoint();
        let r = self.session.as_mut().expect("Schema offen: cab_guard weiter oben").move_cabinet_device(&ort, req.sym, mv);
        match r {
            Ok(()) => {
                self.touch_all();
                let what = match mv {
                    CabMove::Left => "nach links gesetzt".to_string(),
                    CabMove::Right => "nach rechts gesetzt".to_string(),
                    CabMove::ToRail(t) | CabMove::ToRailAt(t, _) => format!("auf Schiene {} gesetzt", t + 1),
                };
                let ch = page.map(|p| vec![p]).unwrap_or_else(|| all_pages(self));
                Ok(self.cab_out(format!("-{tag} {what}."), ch, None))
            }
            Err(e) => {
                self.rollback();
                Err(e)
            }
        }
    }

    /// Kennzeichen eines Geräts der Ansicht (leer, wenn es dort nicht steht).
    fn cab_tag_of(&mut self, ort: &str, sym: i64) -> String {
        match self.session.as_mut().map(|s| s.cabinet_layout(ort)) {
            Some(Ok(rails)) => rails.iter().flat_map(|r| r.groups.iter()).find(|g| g.sym == sym).map(|g| g.tag.clone()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Rechnet das Verschieben durch und stellt den Zustand wieder her: Vorschau der Schienen danach. Das Schema
    /// und der Rückgängig-Verlauf bleiben unverändert.
    pub fn cabinet_plan_move(&mut self, req: &MoveReq) -> MovePlan {
        let fail = |e: String| MovePlan { ok: false, error: e, tag: String::new(), from_rail: 0, to_rail: 0, position: 0, same: false, overfull: false, rails: vec![] };
        if let Err(e) = self.cab_guard() {
            return fail(e);
        }
        let ort = clean_ort(&req.ort);
        let mv = match req.mv() {
            Ok(m) => m,
            Err(e) => return fail(e),
        };
        let before = match self.session.as_mut().expect("Schema offen: cab_guard weiter oben").cabinet_layout(&ort) {
            Ok(r) => r,
            Err(e) => return fail(e),
        };
        let find = |rails: &[msformat::session::CabRail], sym: i64| -> Option<(usize, usize, String)> {
            rails.iter().enumerate().find_map(|(ri, r)| r.groups.iter().position(|g| g.sym == sym).map(|gi| (ri, gi, r.groups[gi].tag.clone())))
        };
        // das Gerät kann auch mit einem Teilgerät benannt sein: das Hauptgerät steht in der Ansicht
        let Some((from_rail, from_pos, tag)) = find(&before, req.sym) else { return fail("Das Gerät steht auf keiner Schiene (oder hat keine Maße).".into()) };
        let main_sym = before[from_rail].groups[from_pos].sym;
        let s = self.session.as_mut().expect("Schema offen: cab_guard weiter oben");
        let snap = s.snapshot();
        let r = s.move_cabinet_device(&ort, main_sym, mv);
        let after = s.cabinet_layout(&ort);
        s.restore_exact(snap);
        if let Err(e) = r {
            return MovePlan { ok: false, error: e, tag, from_rail, to_rail: from_rail, position: from_pos, same: false, overfull: false, rails: rail_infos(before) };
        }
        let after = match after {
            Ok(a) => a,
            Err(e) => return fail(e),
        };
        let (to_rail, position, _) = find(&after, main_sym).unwrap_or((from_rail, from_pos, String::new()));
        let overfull = after.get(to_rail).map(|r| r.used_mm() > r.length_mm + 0.01).unwrap_or(false);
        let same = after == before;
        MovePlan { ok: true, error: String::new(), tag, from_rail, to_rail, position, same, overfull, rails: rail_infos(after) }
    }

    /// Schienen und Geräte einer Seite in Blattpunkten (für das Ziehen mit der Maus).
    pub fn cabinet_geometry(&self, page: i64) -> Vec<CabGeo> {
        let Some(s) = self.session.as_ref() else { return vec![] };
        s.cabinet_geometry(page)
            .into_iter()
            .map(|g| CabGeo {
                ort: g.ort,
                bounds: g.bounds,
                rails: g.rails,
                devices: g.devices.into_iter().map(|d| CabDevBox { sym: d.sym, master: d.master, tag: d.tag, rail: d.rail, rect: d.rect }).collect(),
            })
            .collect()
    }

    /// Gerät der Schaltschrank-Ansicht unter einem Punkt des Blatts.
    pub fn cabinet_hit(&self, page: i64, x: f64, y: f64) -> Option<CabHit> {
        device_at(&self.cabinet_geometry(page), [x, y])
    }

    /// Wohin das Gerät `master` der Ansicht `ort` fiele, wenn es bei (x, y) losgelassen wird.
    pub fn cabinet_target(&self, page: i64, ort: &str, master: i64, x: f64, y: f64) -> Option<CabTarget> {
        let ort = clean_ort(ort);
        let geo = self.cabinet_geometry(page);
        target_at(geo.iter().find(|g| g.ort == ort)?, master, [x, y])
    }
}

// ================================================================== Befehle

fn cab_result(w: &mut Workspace, r: Result<CabinetOut, String>) -> CommandOut {
    match r {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `cab.new` (Schaltschrank anlegen): `ort=3E2;gehaeuse=<Symbol-Id>;blatt=<Nr>;titel=<Text>`. Ohne Gehäuse nimmt der
/// Befehl das einzige oder meldet die Auswahl.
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
            let list = w.cabinet_housings();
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

/// `cab.update` (Schaltschrank aktualisieren): `ort=<Ort>` (Vorgabe: alle Ansichten).
pub fn cab_update(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let ort = get(&args, &["ort", "schrank"]).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.as_str())).map(str::to_string);
    let r = w.cabinet_update(ort.as_deref());
    cab_result(w, r)
}

/// `cab.move` (Gerät im Schaltschrank verschieben): `ort=3E2;geraet=<Nr>;links` | `rechts` | `schiene=<n>` (ans Ende,
/// ab 1) | `schiene=<n>;platz=<i>` (als i-tes Gerät, ab 1). `geraet` ist die Gerätenummer (Sym) oder das Kennzeichen.
pub fn cab_move(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let ort = match get(&args, &["ort", "schrank"]) {
        Some(o) => clean_ort(o),
        None => match w.cabinet_overview().views.as_slice() {
            [one] => one.ort.clone(),
            _ => return out(w, false, "Welcher Schrank? (ort=<Ort>)", vec![]),
        },
    };
    let Some(dev) = get(&args, &["geraet", "gerät", "sym", "kennzeichen"]) else { return out(w, false, "Welches Gerät? (geraet=<Nr oder Kennzeichen>)", vec![]) };
    let sym = match dev.trim().parse::<i64>() {
        Ok(n) => n,
        Err(_) => {
            let want = dev.trim().trim_start_matches(['-', '=', '+']).to_lowercase();
            let hit = w.session.as_mut().and_then(|s| s.cabinet_layout(&ort).ok()).and_then(|rails| rails.into_iter().flat_map(|r| r.groups).find(|g| g.tag.trim_start_matches(['-', '=', '+']).to_lowercase() == want));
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
