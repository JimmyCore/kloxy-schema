//! Verweise folgen (aus `msedit::sheet::linknav`, ohne Oberfläche): Doppelklick oder Strg+Klick auf einen
//! Kontaktspiegel-Platz, eine Verweislage oder eine Abbruchstelle springt zum Gegenstück auf dem anderen Blatt; die Taste J
//! tut das mit der Auswahl; Alt+← / Alt+→ gehen im Verlauf der besuchten Stellen zurück und vor.
//!
//! Der Kern springt nicht selbst: er wählt das Ziel und legt eine Sprungbitte (`Goto`) ab. Die Oberfläche holt sie
//! mit der nächsten Eingabe (`InputOut::goto`) oder über `Workspace::take_goto` und scrollt zum Ziel. Die Fachlogik
//! (Ziele, Orte) steht in `msformat::session::nav`; hier liegen Sprung, Verlauf und die Befehle.
//!
//! Befehle: `xlink.follow` (J), `xlink.goto` (Argument `sym=12`, Wahl aus mehreren Zielen), `nav.back`, `nav.forward`.

use crate::base::geometry::hit;
use crate::commands::CommandOut;
use crate::draw::tools::InputEv;
use crate::out::{no, out_plain};
use crate::workspace::Workspace;
use msformat::session::nav::{column_x, LinkTarget};
use serde::Serialize;

/// Ein Ziel unter mehreren (die Oberfläche lässt wählen).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LinkChoice {
    pub label: String,
    pub sym: i64,
}

/// Bitte an die Oberfläche: Auswahl zeigen, Ansicht verschieben, Fenster öffnen.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Goto {
    /// Blatt der Auswahl
    pub page: i64,
    pub selection: Vec<usize>,
    /// Blattpunkt, auf den die Ansicht springt (Mitte der Auswahl oder der Spalte)
    pub focus: Option<[f64; 2]>,
    /// Rahmen, der kurz aufleuchtet (x0, y0, x1, y1)
    pub flash: Option<[f64; 4]>,
    /// Ansicht auf das Blatt setzen, auch ohne Punkt
    pub scroll: bool,
    pub message: String,
    /// Web-Adresse im Standardbrowser öffnen
    pub url: Option<String>,
    /// mehrere Ziele: die Oberfläche fragt
    pub choices: Vec<LinkChoice>,
}

/// Stelle im Verlauf: Blatt und Auswahl.
#[derive(Clone, Debug)]
pub struct NavPoint {
    pub page: i64,
    pub selection: Vec<usize>,
    /// Art der gewählten Objekte zur Zeit des Merkens (parallel zu `selection`): nach Rückgängig oder Löschen können die
    /// Nummern auf andere Objekte zeigen, dann fällt die Auswahl dort weg
    pub kinds: Vec<String>,
}

/// Verlauf der besuchten Stellen (Alt+← / Alt+→).
#[derive(Default)]
pub struct NavState {
    back: Vec<NavPoint>,
    fwd: Vec<NavPoint>,
}

const NAV_LIMIT: usize = 50;

fn ok(w: &Workspace, message: impl Into<String>) -> CommandOut {
    out_plain(w, true, message)
}

impl Workspace {
    /// Sprungbitte abholen (die Oberfläche tut es nach jedem Befehl und jeder Eingabe).
    pub fn take_goto(&mut self) -> Option<Goto> {
        self.goto.take()
    }

    /// Mitte und Rahmen der Objekte `objs` von Blatt `page`.
    fn box_of(&self, page: i64, objs: &[usize]) -> Option<[f64; 4]> {
        let doc = self.session.as_ref()?.doc(page)?;
        objs.iter().filter_map(|i| doc.objects.get(*i)?.bbox()).fold(None, |b: Option<[f64; 4]>, c| Some(b.map_or(c, |b| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])])))
    }

    /// Die Stelle, von der aus gesprungen wird (Blatt und Auswahl dort).
    fn here(&self, page: i64) -> NavPoint {
        let selection: Vec<usize> = if self.sel_page == page { self.selection.clone() } else { vec![] };
        let doc = self.session.as_ref().and_then(|s| s.doc(page));
        let kinds = selection.iter().map(|i| doc.and_then(|d| d.objects.get(*i)).map(|o| o.raw_kind().to_string()).unwrap_or_default()).collect();
        NavPoint { page, selection, kinds }
    }

    fn push_nav(&mut self, page: i64) {
        let here = self.here(page);
        self.xnav.back.push(here);
        if self.xnav.back.len() > NAV_LIMIT {
            self.xnav.back.remove(0);
        }
        self.xnav.fwd.clear();
    }

    /// Auswahl und Sprungbitte für `objs` auf `page`.
    fn show(&mut self, page: i64, objs: Vec<usize>, message: String) {
        let b = self.box_of(page, &objs);
        self.selection = objs.clone();
        self.sel_page = page;
        self.goto = Some(Goto {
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

    /// Zum Gerät `sym` springen (Verlauf: `from` ist das Blatt, von dem aus gesprungen wird).
    pub(crate) fn jump_to_sym(&mut self, from: i64, sym: i64, label: &str) -> bool {
        // die Wahl aus mehreren Zielen ist mit diesem Sprung (oder seinem Misserfolg) erledigt
        self.xfrom = 0;
        let Some((page, objs)) = self.session.as_mut().and_then(|s| s.locate_sym(sym)) else {
            self.set_message(format!("Ziel {label} nicht gefunden."));
            return false;
        };
        self.push_nav(from);
        self.show(page, objs, format!("→ {label}   (Alt+← zurück)"));
        true
    }

    /// Wohin zeigt das Objekt `o`? `any_device`: jedes Gerät gilt (Strg+Klick, J), sonst nur Verweisobjekte
    /// (Doppelklick). `true` = übernommen (gesprungen, Wahl angeboten oder Adresse gemeldet).
    pub(crate) fn follow_object(&mut self, page: i64, o: usize, any_device: bool) -> bool {
        // eine frühere, nicht zu Ende gebrachte Wahl aus mehreren Zielen gilt nicht mehr
        self.xfrom = 0;
        let Some(s) = self.session.as_ref() else { return false };
        if let Some(url) = s.url_of(page, o) {
            let message = format!("Öffnet im Browser: {url}");
            self.goto = Some(Goto { page, url: Some(url), message: message.clone(), ..Default::default() });
            self.set_message(message);
            return true;
        }
        // Verweistexte Prinzip ↔ Elektro („/12.3“ in der Gruppe am Prinzip-Symbol, „/3.4“ am Gerät)
        let xt = self.xref_text_targets(page, o);
        if !xt.is_empty() {
            let Some(s) = self.session.as_ref() else { return false };
            let targets: Vec<LinkTarget> = xt
                .iter()
                .filter_map(|(pg, sym)| {
                    let r = s.project()?.sym(*sym)?;
                    Some(LinkTarget { label: s.sym_label(r, *pg), page: *pg, sym: *sym, pt: None })
                })
                .collect();
            match targets.len() {
                0 => self.set_message("Verweis ohne Ziel (das verknüpfte Gerät fehlt)."),
                1 => {
                    let t = targets[0].clone();
                    self.jump_to_sym(page, t.sym, &t.label);
                }
                _ => {
                    let choices = targets.iter().map(|t| LinkChoice { label: t.label.clone(), sym: t.sym }).collect();
                    self.xfrom = page;
                    self.goto = Some(Goto { page, choices, message: "Springen zu …".into(), ..Default::default() });
                    self.set_message("Mehrere Ziele: bitte eins wählen.");
                }
            }
            return true;
        }
        let Some(s) = self.session.as_ref() else { return false };
        let is_link = s.is_link_object(page, o);
        if !any_device && !is_link {
            return false;
        }
        let targets = s.link_targets(page, o);
        match targets.len() {
            0 => {
                if !is_link {
                    return false;
                }
                // ohne Gegenstück dorthin, wo der Lagetext hinweist („/12.3“ = Blatt 12, Spalte 3)
                let place = s.place_text_of(page, o).and_then(|t| s.place_of_text(&t));
                match place {
                    Some((p, col)) => {
                        let Some(d) = s.doc(p) else { return false };
                        let h = d.header();
                        let x = column_x(d, col);
                        let dx = if h.paths[2] > 0.0 { h.paths[2] } else { 200.0 };
                        let (flash, focus) = ([x - dx / 2.0, h.frame[1], x + dx / 2.0, h.frame[1] + h.frame[3]], [x, h.paper[3] / 2.0]);
                        self.push_nav(page);
                        self.selection.clear();
                        self.sel_page = p;
                        let message = format!("→ Blatt {p}, Spalte {col} (kein verbundenes Gegenstück, Lage aus dem Text)   Alt+← zurück");
                        self.goto = Some(Goto { page: p, focus: Some(focus), flash: Some(flash), scroll: true, message: message.clone(), ..Default::default() });
                        self.set_message(message);
                    }
                    None => self.set_message("Verweis ohne Ziel (Platz frei oder Gegenstück fehlt)."),
                }
                true
            }
            1 => {
                let t = targets[0].clone();
                self.jump_to_sym(page, t.sym, &t.label);
                true
            }
            _ => {
                let choices = targets.iter().map(|t: &LinkTarget| LinkChoice { label: t.label.clone(), sym: t.sym }).collect();
                self.xfrom = page;
                self.goto = Some(Goto { page, choices, message: "Springen zu …".into(), ..Default::default() });
                self.set_message("Mehrere Ziele: bitte eins wählen.");
                true
            }
        }
    }

    /// Doppelklick (`any_device` falsch) oder Strg+Klick (wahr) auf ein Objekt unter dem Zeiger.
    pub(crate) fn follow_at(&mut self, ev: &InputEv, any_device: bool) -> bool {
        let items = self.page_items(ev.page);
        let found = {
            let Some(doc) = self.session.as_ref().and_then(|s| s.doc(ev.page)) else { return false };
            hit(&items, [ev.x, ev.y], ev.tol * 1.5, |o| doc.objects.get(o).is_some())
        };
        match found {
            Some(o) => self.follow_object(ev.page, o, any_device),
            None => false,
        }
    }

    /// Alt+← (`back`) und Alt+→: eine Stelle im Verlauf zurück oder vor.
    pub fn nav_go(&mut self, back: bool) -> Result<(), String> {
        let here_page = if self.view_page > 0 { self.view_page } else { self.sel_page };
        let empty = if back { "Kein vorheriger Verweis." } else { "Kein nächster Verweis." };
        // erst prüfen, dann entnehmen: Einträge, deren Blatt es nicht mehr gibt, fallen weg; der Verlauf und die jetzige
        // Stelle bleiben sonst unberührt
        let mut found: Option<(NavPoint, Vec<usize>)> = None;
        let mut dropped = false;
        while let Some(p) = if back { self.xnav.back.pop() } else { self.xnav.fwd.pop() } {
            let Some(doc) = self.session.as_ref().and_then(|s| s.doc(p.page)) else {
                dropped = true;
                continue;
            };
            let sel: Vec<usize> = p
                .selection
                .iter()
                .enumerate()
                .filter(|(k, i)| doc.objects.get(**i).map(|o| p.kinds.get(*k).map(|kd| *kd == o.raw_kind()).unwrap_or(false)).unwrap_or(false))
                .map(|(_, i)| *i)
                .collect();
            found = Some((p, sel));
            break;
        }
        let Some((p, sel)) = found else { return Err(if dropped { "Das Blatt gibt es nicht mehr.".into() } else { empty.to_string() }) };
        let here = self.here(here_page);
        if back {
            self.xnav.fwd.push(here);
        } else {
            self.xnav.back.push(here);
        }
        self.xfrom = 0;
        self.show(p.page, sel, if back { "Zurück".into() } else { "Vor".into() });
        Ok(())
    }

    /// Anzahl der Stellen im Verlauf (zurück, vor).
    pub fn nav_depth(&self) -> (usize, usize) {
        (self.xnav.back.len(), self.xnav.fwd.len())
    }
}

/// `xlink.follow` (Taste J): dem Verweis der Auswahl folgen.
pub fn follow_selection(w: &mut Workspace) -> CommandOut {
    if w.selection.is_empty() {
        return no(w, "Nichts gewählt.");
    }
    let page = w.sel_page;
    let sel = w.selection.clone();
    for o in sel {
        if w.follow_object(page, o, true) {
            let m = w.take_message();
            return ok(w, m);
        }
    }
    no(w, "Die Auswahl hat keinen Verweis.")
}

/// `xlink.goto`: Argument `sym=12` (Wahl aus mehreren Zielen).
pub fn goto_sym(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let sym = arg.unwrap_or("").split(';').find_map(|p| p.trim().strip_prefix("sym=")).and_then(|v| v.trim().parse::<i64>().ok());
    let Some(sym) = sym else { return no(w, "Kein Ziel angegeben.") };
    let label = {
        let s = w.session.as_ref();
        s.and_then(|s| {
            let p = s.project()?;
            let r = p.sym(sym)?;
            let page = p.page_by_index(r.get_str("pge")?.trim().parse().ok()?)?.num;
            Some(s.sym_label(r, page))
        })
        .unwrap_or_else(|| format!("Symbol {sym}"))
    };
    // das Blatt der Wahl gilt nur, solange die Ansicht noch dort ist (sonst wurde die Wahl abgebrochen)
    let from = if w.xfrom > 0 && (w.view_page == 0 || w.view_page == w.xfrom) {
        w.xfrom
    } else if w.view_page > 0 {
        w.view_page
    } else {
        w.sel_page
    };
    w.xfrom = 0;
    if w.jump_to_sym(from, sym, &label) {
        let m = w.take_message();
        ok(w, m)
    } else {
        let m = w.take_message();
        no(w, m)
    }
}

/// `nav.back` und `nav.forward`.
pub fn navigate(w: &mut Workspace, back: bool) -> CommandOut {
    match w.nav_go(back) {
        Ok(()) => {
            let m = w.take_message();
            ok(w, m)
        }
        Err(e) => no(w, e),
    }
}
