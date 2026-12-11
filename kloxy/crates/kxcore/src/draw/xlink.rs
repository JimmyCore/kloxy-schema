//! Following references: double click or Ctrl+click on a
//! contact mirror slot, a reference location or a break point jumps to the counterpart on the other page; the key J
//! does that with the selection; Alt+← / Alt+→ go back and forward in the history of visited places.
//!
//! The core does not jump itself: it selects the target and leaves a jump request (`Goto`). The UI fetches it
//! with the next input (`InputOut::goto`) or through `Workspace::take_goto` and scrolls to the target. The domain logic
//! (targets, places) is in `kxmodel::links`, read from the model on either store; here are the jump, the history and
//! the commands.
//!
//! Commands: `xlink.follow` (J), `xlink.goto` (argument `sym=12`, choice among several targets), `nav.back`, `nav.forward`.

use crate::base::geometry::hit;
use crate::commands::CommandOut;
use crate::draw::tools::InputEv;
use crate::out::{no, out_plain};
use crate::workspace::{Document, Workspace};
use kxmodel::links::{self, LinkTarget};
use kxmodel::ElementId;
use serde::Serialize;

/// One target among several (the UI lets the user choose).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LinkChoice {
    pub label: String,
    pub sym: kxmodel::PlacementId,
}

/// Request to the UI: show the selection, move the view, open a window.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Goto {
    /// page of the selection
    pub page: i64,
    pub selection: Vec<ElementId>,
    /// page point the view jumps to (middle of the selection or of the column)
    pub focus: Option<[f64; 2]>,
    /// frame that flashes briefly (x0, y0, x1, y1)
    pub flash: Option<[f64; 4]>,
    /// set the view to the page, also without a point
    pub scroll: bool,
    pub message: String,
    /// web address to open in the default browser
    pub url: Option<String>,
    /// several targets: the UI asks
    pub choices: Vec<LinkChoice>,
}

/// Place in the history: page and selection.
#[derive(Clone, Debug)]
pub struct NavPoint {
    pub page: i64,
    pub selection: Vec<ElementId>,
    /// Kind of the selected objects when remembered (parallel to `selection`): after undo an id may carry another
    /// object, then the selection is dropped there
    pub kinds: Vec<String>,
}

/// History of the visited places (Alt+← / Alt+→).
#[derive(Default)]
pub struct NavState {
    back: Vec<NavPoint>,
    fwd: Vec<NavPoint>,
}

const NAV_LIMIT: usize = 50;

fn ok(w: &Workspace, message: impl Into<String>) -> CommandOut {
    out_plain(w, true, message)
}

impl Document {
    /// Frame around the objects `objs` of page `page`.
    fn box_of(&self, page: i64, objs: &[ElementId]) -> Option<[f64; 4]> {
        let m = self.model(page)?;
        objs.iter().filter_map(|i| m.extent(*i)).fold(None, |b: Option<[f64; 4]>, c| Some(b.map_or(c, |b| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])])))
    }

    /// Makes sure page `num` is read, so its model and head answer; `false` when there is no such page.
    fn page_ready(&mut self, num: i64) -> bool {
        match (&mut self.session, &self.kloxy) {
            (Some(s), _) => s.ensure_loaded(num).is_ok(),
            (None, Some(k)) => k.sheet_numbered(num).is_some(),
            _ => false,
        }
    }

    /// `Kontakt -K1 (13) /12.3` for the placement `p`; empty when the project has none.
    pub(crate) fn placement_label(&self, p: kxmodel::PlacementId) -> String {
        let Some(book) = self.book() else { return String::new() };
        let head = |page: i64| self.plant_and_place(page);
        let tag_text = |t: &str| self.tag_text(t);
        links::label(&book.devices(), p, &links::LabelRules { head: &head, tag_text: &tag_text })
    }

    /// Page and parts of the whole device group of the placement `p`, the sheet read first.
    fn locate(&mut self, p: kxmodel::PlacementId) -> Option<(i64, Vec<ElementId>)> {
        let page = self.book()?.devices().placement(p).map(|i| i.page).filter(|n| *n != 0)?;
        if !self.page_ready(page) {
            return None;
        }
        let members = self.model(page)?.group_by_placement(p)?.members.clone();
        Some((page, members))
    }
}

impl Workspace {
    /// Fetches the jump request (the UI does that after every command and input).
    pub fn take_goto(&mut self) -> Option<Goto> {
        self.view.take_goto()
    }

    /// The place the jump starts from (page and selection there).
    fn here(&self, page: i64) -> NavPoint {
        let selection: Vec<ElementId> = if self.view.sel_page() == page { self.sel_ids() } else { vec![] };
        let m = self.doc.model(page);
        let kinds = selection.iter().map(|i| m.as_ref().map(|m| kxewf::model::kind_name(m, *i)).unwrap_or_default()).collect();
        NavPoint { page, selection, kinds }
    }

    fn push_nav(&mut self, page: i64) {
        let here = self.here(page);
        self.view.nav_mut().back.push(here);
        if self.view.nav_mut().back.len() > NAV_LIMIT {
            self.view.nav_mut().back.remove(0);
        }
        self.view.nav_mut().fwd.clear();
    }

    /// Selection and jump request for `objs` on `page`.
    fn show(&mut self, page: i64, objs: Vec<ElementId>, message: String) {
        let b = self.doc.box_of(page, &objs);
        self.select_ids(page, objs.clone());
        self.view.go_to(Goto {
            page,
            selection: objs,
            focus: b.map(|b| [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]),
            flash: b.map(|b| [b[0] - 6.0, b[1] - 6.0, b[2] + 6.0, b[3] + 6.0]),
            scroll: true,
            message: message.clone(),
            ..Default::default()
        });
        self.set_message(message);
    }

    /// Jumps to device `sym` (history: `from` is the page the jump starts from).
    pub(crate) fn jump_to_sym(&mut self, from: i64, sym: kxmodel::PlacementId, label: &str) -> bool {
        // the choice among several targets is settled with this jump (or its failure)
        self.view.set_jump_from(0);
        let Some((page, objs)) = self.doc.locate(sym) else {
            self.set_message(format!("Ziel {label} nicht gefunden."));
            return false;
        };
        self.push_nav(from);
        self.show(page, objs, format!("→ {label}   (Alt+← zurück)"));
        true
    }

    /// Where does object `o` point to? `any_device`: every device counts (Ctrl+click, J), else only reference objects
    /// (double click). `true` = handled (jumped, choice offered or address reported).
    pub(crate) fn follow_object(&mut self, page: i64, o: ElementId, any_device: bool) -> bool {
        // an earlier, unfinished choice among several targets no longer applies
        self.view.set_jump_from(0);
        let Some(m) = self.doc.model(page) else { return false };
        if let Some(url) = links::text_of(&m, o).and_then(kxewf::session::nav::url_in) {
            let message = format!("Öffnet im Browser: {url}");
            self.view.go_to(Goto { page, url: Some(url), message: message.clone(), ..Default::default() });
            self.set_message(message);
            return true;
        }
        // reference texts principle ↔ electrical ("/12.3" in the group at the principle symbol, "/3.4" at the device)
        let xt = self.doc.xref_text_targets(page, o);
        if !xt.is_empty() {
            let targets: Vec<LinkTarget> = xt
                .iter()
                .filter_map(|(pg, sym)| {
                    let label = self.doc.placement_label(*sym);
                    (!label.is_empty()).then_some(LinkTarget { label, page: *pg, placement: *sym })
                })
                .collect();
            match targets.len() {
                0 => self.set_message("Verweis ohne Ziel (das verknüpfte Gerät fehlt)."),
                1 => {
                    let t = targets[0].clone();
                    self.jump_to_sym(page, t.placement, &t.label);
                }
                _ => {
                    let choices = targets.iter().map(|t| LinkChoice { label: t.label.clone(), sym: t.placement }).collect();
                    self.view.set_jump_from(page);
                    self.view.go_to(Goto { page, choices, message: "Springen zu …".into(), ..Default::default() });
                    self.set_message("Mehrere Ziele: bitte eins wählen.");
                }
            }
            return true;
        }
        let is_link = links::is_link(&m, o);
        if !any_device && !is_link {
            return false;
        }
        let targets = self.doc.link_targets(page, o);
        match targets.len() {
            0 => {
                if !is_link {
                    return false;
                }
                // without a counterpart to where the location text points ("/12.3" = page 12, column 3)
                let place = links::place_text(&m, o).and_then(|t| links::place_of_text(&t, &self.doc.page_nums()));
                match place {
                    Some((p, col)) => {
                        let Some(h) = self.doc.page_ready(p).then(|| self.doc.header(p)).flatten() else { return false };
                        let x = h.path_mid(col);
                        let dx = h.path_width();
                        let (flash, focus) = ([x - dx / 2.0, h.frame[1], x + dx / 2.0, h.frame[1] + h.frame[3]], [x, h.paper[3] / 2.0]);
                        self.push_nav(page);
                        self.view.clear_selection();
                        self.view.set_sel_page(p);
                        let message = format!("→ Blatt {p}, Spalte {col} (kein verbundenes Gegenstück, Lage aus dem Text)   Alt+← zurück");
                        self.view.go_to(Goto { page: p, focus: Some(focus), flash: Some(flash), scroll: true, message: message.clone(), ..Default::default() });
                        self.set_message(message);
                    }
                    None => self.set_message("Verweis ohne Ziel (Platz frei oder Gegenstück fehlt)."),
                }
                true
            }
            1 => {
                let t = targets[0].clone();
                self.jump_to_sym(page, t.placement, &t.label);
                true
            }
            _ => {
                let choices = targets.iter().map(|t: &LinkTarget| LinkChoice { label: t.label.clone(), sym: t.placement }).collect();
                self.view.set_jump_from(page);
                self.view.go_to(Goto { page, choices, message: "Springen zu …".into(), ..Default::default() });
                self.set_message("Mehrere Ziele: bitte eins wählen.");
                true
            }
        }
    }

    /// Double click (`any_device` false) or Ctrl+click (true) on an object under the pointer.
    pub(crate) fn follow_at(&mut self, ev: &InputEv, any_device: bool) -> bool {
        let items = self.doc.page_items(ev.page);
        let found = {
            let Some(m) = self.doc.model(ev.page) else { return false };
            hit(&items, [ev.x, ev.y], ev.tol * 1.5, |o| m.has(o))
        };
        match found {
            Some(o) => self.follow_object(ev.page, o, any_device),
            None => false,
        }
    }

    /// Alt+← (`back`) and Alt+→: one place back or forward in the history.
    pub fn nav_go(&mut self, back: bool) -> Result<(), String> {
        let here_page = if self.view.page() > 0 { self.view.page() } else { self.view.sel_page() };
        let empty = if back { "Kein vorheriger Verweis." } else { "Kein nächster Verweis." };
        // check first, then take: entries whose page no longer exists are dropped; the history and the current
        // place stay untouched otherwise
        let mut found: Option<(NavPoint, Vec<ElementId>)> = None;
        let mut dropped = false;
        while let Some(p) = if back { self.view.nav_mut().back.pop() } else { self.view.nav_mut().fwd.pop() } {
            let Some(m) = self.doc.model(p.page) else {
                dropped = true;
                continue;
            };
            let sel: Vec<ElementId> =
                p.selection.iter().enumerate().filter(|(k, i)| m.has(**i) && p.kinds.get(*k).is_some_and(|kd| *kd == kxewf::model::kind_name(&m, **i))).map(|(_, i)| *i).collect();
            found = Some((p, sel));
            break;
        }
        let Some((p, sel)) = found else { return Err(if dropped { "Das Blatt gibt es nicht mehr.".into() } else { empty.to_string() }) };
        let here = self.here(here_page);
        if back {
            self.view.nav_mut().fwd.push(here);
        } else {
            self.view.nav_mut().back.push(here);
        }
        self.view.set_jump_from(0);
        self.show(p.page, sel, if back { "Zurück".into() } else { "Vor".into() });
        Ok(())
    }

    /// Number of places in the history (back, forward).
    pub fn nav_depth(&self) -> (usize, usize) {
        (self.view.nav().back.len(), self.view.nav().fwd.len())
    }
}

/// `xlink.follow` (key J): follows the reference of the selection.
pub fn follow_selection(w: &mut Workspace) -> CommandOut {
    if w.view.selection().is_empty() {
        return no(w, "Nichts gewählt.");
    }
    let page = w.view.sel_page();
    let sel = w.sel_ids();
    for o in sel {
        if w.follow_object(page, o, true) {
            let m = w.take_message();
            return ok(w, m);
        }
    }
    no(w, "Die Auswahl hat keinen Verweis.")
}

/// `xlink.goto`: argument `sym=12` (choice among several targets).
pub fn goto_sym(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let sym = arg.unwrap_or("").split(';').find_map(|p| p.trim().strip_prefix("sym=")).and_then(|v| v.parse::<kxmodel::PlacementId>().ok());
    let Some(sym) = sym else { return no(w, "Kein Ziel angegeben.") };
    let label = Some(w.doc.placement_label(sym)).filter(|l| !l.is_empty()).unwrap_or_else(|| format!("Symbol {sym}"));
    // the page of the choice only applies while the view is still there (else the choice was cancelled)
    let from = if w.view.jump_from() > 0 && (w.view.page() == 0 || w.view.page() == w.view.jump_from()) {
        w.view.jump_from()
    } else if w.view.page() > 0 {
        w.view.page()
    } else {
        w.view.sel_page()
    };
    w.view.set_jump_from(0);
    if w.jump_to_sym(from, sym, &label) {
        let m = w.take_message();
        ok(w, m)
    } else {
        let m = w.take_message();
        no(w, m)
    }
}

/// `nav.back` and `nav.forward`.
pub fn navigate(w: &mut Workspace, back: bool) -> CommandOut {
    match w.nav_go(back) {
        Ok(()) => {
            let m = w.take_message();
            ok(w, m)
        }
        Err(e) => no(w, e),
    }
}
