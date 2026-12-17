//! Tools: place symbol, feeder, point, text and wire by length. Belongs to `tools.rs` (state, snap,
//! selection, wire tool and dispatch of input); everything here is further methods of `Workspace`.

use crate::base::geometry::hit;
use crate::draw::tools::*;
use crate::workspace::Workspace;
use kxmodel::edit::{Edit, EditError};
use kxmodel::P;
use kxsdk::api::wiring::linemode::LineMode;

/// Layout of a field feeder (see `Workspace::feeder_layout`).
pub(crate) struct FeederLayout {
    /// snapped pointer: first core on the terminal line
    pub at: P,
    pub plan: kxsdk::api::wiring::feeder::Plan,
    /// the terminal line is an existing terminal row
    pub row: bool,
    pub paths: std::rc::Rc<kxsdk::api::wiring::feeder::FieldPaths>,
}

/// Field feeder tool: what a click would set now (wires are in `InputOut::preview`).
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq)]
pub struct FeederPreview {
    /// insertion point of the field device (the shadow image stands there)
    pub device: P,
    /// terminal line
    pub k: f64,
    /// terminals, left to right
    pub terms: Vec<P>,
    /// aligned with an existing terminal row
    pub row: bool,
}

impl Workspace {
    // ---------------------------------------------------------------- Place symbol

    /// Switches the place tool on with this symbol.
    pub fn start_place(&mut self, id: &str) -> Result<String, String> {
        use kxsdk::api::symbols::SymbolLibrary;
        let info = self.doc.book.placement_symbol(id).ok_or_else(|| format!("Symbol „{id}“ nicht gefunden."))?;
        self.tool.cancel();
        self.tool.tool = Tool::Place;
        self.tool.place = Some(info.id);
        // every symbol starts unturned
        self.tool.place_rot = 0;
        self.tool.place_mirror = false;
        self.tool.place_geom = None;
        self.tool.place_auto = None;
        let n = info.variants;
        let tab = if n > 1 { format!(", Tab: Variante (eine von {n})") } else { String::new() };
        Ok(format!("SYMBOL {}, Position angeben{tab}, R dreht, Umschalt+R spiegelt, Alt: ohne Fang (Esc beendet)", info.name))
    }

    // ---------------------------------------------------------------- Field feeder

    /// Switches the field feeder tool on with this device. Returns the message and the symbol id of the device (shadow image).
    pub fn start_feeder(&mut self, device: &str) -> Result<(String, String), String> {
        let roles = self.doc.book.chosen_roles().clone();
        let idx = self.doc.book.index();
        let fp = kxsdk::api::wiring::feeder::resolve(&idx, &roles, device)?;
        let ghost = idx.iter().find(|s| s.path == fp.device).map(|s| s.id.clone()).unwrap_or_default();
        self.tool.cancel();
        self.tool.tool = Tool::Feeder;
        self.tool.feeder = Some(fp.name.clone());
        self.tool.feeder_paths = Some((fp.name.clone(), std::rc::Rc::new(fp.clone())));
        Ok((format!("FELDABGANG {}, Klemmenlinie wählen und klicken (Esc beendet)", fp.name), ghost))
    }

    pub(crate) fn input_feeder(&mut self, ev: &InputEv, out: &mut InputOut) {
        let (c, _) = self.snap_point(ev.page, [ev.x, ev.y], ev.tol);
        match ev.kind.as_str() {
            // preview == click: the same plan (terminal line at the nearest terminal row, device in its band below)
            "move" | "up" => self.feeder_preview(ev.page, c, out),
            "down" => {
                out.snap = Some(c);
                let Some(dev) = self.tool.feeder.clone() else { return };
                let res = if self.tool.chain.is_some() { self.place_chain(ev.page, c) } else { self.place_feeder(ev.page, &dev, c, true).map(|r| r.0) };
                match res {
                    Ok(msg) => {
                        self.doc.touch(ev.page);
                        out.committed = Some(self.doc.gen);
                        self.set_message(msg);
                    }
                    Err(e) => {
                        // place_feeder checks before it takes a checkpoint: nothing to drop here
                        self.set_message(e);
                    }
                }
                // the preview stays after the click (otherwise the shadow image would blink until the next move)
                self.feeder_preview(ev.page, c, out);
            }
            "cancel" => {
                self.tool.cancel();
                self.tool.tool = Tool::Select;
                self.tool.feeder = None;
                self.tool.feeder_paths = None;
                self.tool.chain = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }

    /// Preview of the field feeder for the snapped pointer `c`: mark on the terminal line (as insertion point), wires, device, terminals.
    fn feeder_preview(&mut self, page: i64, c: P, out: &mut InputOut) {
        out.snap = Some(c);
        let Some(dev) = self.tool.feeder.clone() else { return };
        match self.feeder_layout(page, &dev, c) {
            Ok(l) => {
                out.snap = Some(l.at);
                self.tool.snap_kind.set(crate::draw::snap::SnapKind::Insert);
                out.preview = l.plan.wires.iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect();
                out.feeder = Some(FeederPreview { device: l.plan.device, k: l.plan.k, terms: l.plan.terms.clone(), row: l.row });
                if l.row {
                    out.hint = Some("an der Klemmenreihe ausgerichtet".into());
                }
            }
            Err(e) => out.hint = Some(e),
        }
    }

    /// Layout of a field feeder for the pointer `at`: the terminal line snaps to an existing terminal row near `at`
    /// (at most 60 pt away), the first core to the 10 pt grid of the library devices. Preview and click both use this.
    pub(crate) fn feeder_layout(&mut self, page: i64, device: &str, at: P) -> Result<FeederLayout, String> {
        use kxsdk::api::wiring::feeder as fd;
        let fp = match &self.tool.feeder_paths {
            Some((n, fp)) if n == device => fp.clone(),
            _ => {
                let roles = self.doc.book.chosen_roles().clone();
                let fp = std::rc::Rc::new(fd::resolve(&self.doc.book.index(), &roles, device)?);
                self.tool.feeder_paths = Some((device.to_string(), fp.clone()));
                fp
            }
        };
        // if the body of the device reaches above its pins (a sensor with its pins in the box), it stands that much
        // lower: otherwise cable, cable tag and device texts would lie on top of each other
        let y0 = fp.pins.first().map(|p| p.1[1]).unwrap_or(0.0);
        // (the 2 pt border of the frame does not count: devices with the pins on top stay where they were)
        let above = self.doc.book.symbol(&fp.device).map(|d| d.frame).map(|f| (f[1] + f[3] - y0 - 2.0).max(0.0)).unwrap_or(0.0);
        let bands = fd::Bands { device: fd::DEVICE_DY + (above / 10.0).ceil() * 10.0, ..fd::Bands::default() };
        let hdr = self.doc.header(page).ok_or("Blatt nicht gefunden")?;
        // pins of library devices lie on the 10 pt grid from the origin of the sheet
        let snap = |v: f64, z: f64| z + ((v - z) / 10.0).round() * 10.0;
        let minx = fp.pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min);
        let lx = snap(at[0], hdr.zero[0]);
        // the same rule as `fd::snap_line` (nearest terminal row at most 60 pt away), the rows are searched only once
        let ly = snap(at[1], hdr.zero[1]);
        let near =
            self.doc.model(page).map(|m| m.terminal_rows()).unwrap_or_default().into_iter().map(|r| r.0).filter(|y| (y - ly).abs() <= 60.0).min_by(|a, b| (a - ly).abs().total_cmp(&(b - ly).abs()));
        let (k, row) = (near.unwrap_or(ly), near.is_some());
        let pl = fd::plan(&fp.pins, lx - minx, k, &bands)?;
        let p = hdr.paper;
        let inside = |x: f64, y: f64| x >= p[0] && y >= p[1] && x <= p[0] + p[2] && y <= p[1] + p[3];
        let right = pl.xs.last().copied().unwrap_or(lx);
        if !inside(lx, k + fd::STUB) || !inside(right, k - bands.device - 60.0) {
            return Err("Der Feldabgang passt dort nicht aufs Blatt. Eine Klemmenlinie weiter oben wählen.".into());
        }
        Ok(FeederLayout { at: [lx, k], plan: pl, row, paths: fp })
    }

    /// Sets a field feeder after `feeder_layout` (the same layout as the preview).
    /// Checks everything before drawing; only then is the undo step made.
    /// `checkpoint`: own undo step (otherwise the feeder belongs to the step of the caller).
    pub(crate) fn place_feeder(&mut self, page: i64, device: &str, at: P, checkpoint: bool) -> Result<(String, kxsdk::api::wiring::feeder::Placed), String> {
        use kxsdk::api::wiring::feeder as fd;
        let FeederLayout { plan: pl, paths: fp, .. } = self.feeder_layout(page, device, at)?;
        let mut load = |p: &std::path::Path| self.doc.book.symbol(p).ok_or_else(|| format!("Symbol {} ist defekt", p.display()));
        let dev = load(&fp.device)?;
        let (sf, sn, cf, cn) = (load(&fp.term_first)?, load(&fp.term_next)?, load(&fp.cab_first)?, load(&fp.cab_next)?);
        let sp = match &fp.term_pe {
            Some(p) => Some(load(p)?),
            None => None,
        };
        let sno = match &fp.term_n {
            Some(p) => Some(load(p)?),
            None => None,
        };
        let names: Vec<String> = pl.xs.iter().map(|px| fp.pins.iter().find(|q| ((pl.device[0] + q.1[0]) - px).abs() < 0.01).map(|q| q.0.trim().to_string()).unwrap_or_default()).collect();
        let sym = kxsdk::api::ops::symbol;
        let syms =
            fd::FieldSyms { device: sym(&dev), term_first: sym(&sf), term_next: sym(&sn), term_pe: sp.as_deref().map(sym), term_n: sno.as_deref().map(sym), cab_first: sym(&cf), cab_next: sym(&cn) };
        // tagged by path: every feeder has its own strip (as in the reference project)
        let new_strip = self.doc.tag_rule_on();
        let placed = self
            .doc
            .edit_joined(page, !checkpoint, |s| {
                let sheet = s.open_sheet(page).ok_or_else(|| EditError::Refused(format!("Das Blatt {page} gibt es nicht.")))?;
                Ok(fd::place(s, sheet, &pl, &names, &syms, true, new_strip))
            })
            .map_err(|e| e.to_string())?
            .value;
        self.select_ids(page, placed.objects.clone());
        Ok((format!("Feldabgang {} gesetzt: Klemmen {} {}, Kabel {}, Gerät {}", fp.name, placed.strip_tag, placed.terminals.join(" "), placed.cable_tag, placed.device_tag), placed))
    }

    // ---------------------------------------------------------------- Point

    pub(crate) fn input_point(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        let (c, _) = self.snap_point(ev.page, raw, ev.tol);
        match ev.kind.as_str() {
            "move" => out.snap = Some(c),
            "down" => {
                if self.doc.edit(ev.page, |s| kxsdk::api::ops::apply(s, ev.page, |sheet| Edit::AddJunction { sheet, at: c })).is_ok() {
                    self.automations.drawn(ev.page, "add_junction", || serde_json::json!({"x":c[0],"y":c[1]}));
                    out.committed = Some(self.doc.gen);
                }
                out.snap = Some(c);
            }
            "cancel" => self.set_message("*Abbruch*"),
            _ => {}
        }
    }

    // ---------------------------------------------------------------- Text

    pub(crate) fn input_text(&mut self, ev: &InputEv, out: &mut InputOut) {
        let (c, _) = self.snap_point(ev.page, [ev.x, ev.y], ev.tol);
        match ev.kind.as_str() {
            "move" => out.snap = Some(c),
            "down" => {
                self.tool.text_at = Some((ev.page, c));
                out.ask_text = Some(c);
                out.snap = Some(c);
                self.set_message("TEXT eingeben, Enter fügt ein");
            }
            "cancel" => {
                self.tool.text_at = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }

    /// Inserts a text at the chosen place. `arg`: first line the font size, then the text.
    pub fn commit_text(&mut self, arg: &str) -> Result<i64, String> {
        let Some((page, at)) = self.tool.text_at else { return Err("Erst mit dem Text-Werkzeug eine Stelle auf dem Blatt wählen.".into()) };
        let (size, text) = arg.split_once('\n').unwrap_or(("12", arg));
        if crate::base::num::is_nonfinite_number(size) {
            return Err(format!("Schriftgrösse „{}“ ist keine endliche Zahl.", size.trim()));
        }
        let size: f64 = crate::base::num::parse_f64(size).filter(|v| (4.0..=72.0).contains(v)).unwrap_or(12.0);
        if text.trim().is_empty() {
            return Err("Der Text ist leer.".into());
        }
        let text = text.trim_end();
        self.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, |sheet| Edit::AddText { sheet, at, text: text.to_string(), size })).map_err(|e| e.to_string())?;
        self.automations.drawn(page, "add_text", || serde_json::json!({"x":at[0],"y":at[1],"text":text,"size":size}));
        self.tool.text_at = None;
        Ok(page)
    }

    /// The spot the field tool picked: sheet and point.
    pub(crate) fn field_spot(&self) -> Option<(i64, P)> {
        self.tool.text_at
    }

    /// Forgets the spot once its field is placed.
    pub(crate) fn clear_field_spot(&mut self) {
        self.tool.text_at = None;
    }

    /// The field tool of the form editor: the click picks the spot, the UI asks for the field.
    pub(crate) fn input_field(&mut self, ev: &InputEv, out: &mut InputOut) {
        let (c, _) = self.snap_point(ev.page, [ev.x, ev.y], ev.tol);
        match ev.kind.as_str() {
            "move" => out.snap = Some(c),
            "down" => {
                self.tool.text_at = Some((ev.page, c));
                out.ask_field = Some(c);
                out.snap = Some(c);
                self.set_message("FELD wählen, Enter setzt es");
            }
            "cancel" => {
                self.tool.text_at = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- Change text

    /// Double click on a free text: selects it and reports text and object for the dialog. `true` = taken.
    pub(crate) fn edit_text_at(&mut self, ev: &InputEv, out: &mut InputOut) -> bool {
        let items = self.doc.page_items(ev.page);
        let found = {
            let Some(m) = self.doc.model(ev.page) else { return false };
            let locked = self.doc.locked_set(ev.page);
            let text_of = |o: kxmodel::ElementId| match m.what(o) {
                kxmodel::What::Text(k) => m.texts.get(*k).map(|t| t.text.clone()),
                _ => None,
            };
            let ok = |o: kxmodel::ElementId| !locked.contains(&o) && text_of(o).is_some();
            hit(&items, [ev.x, ev.y], ev.tol * 1.5, ok).and_then(|o| text_of(o).map(|t| (o, t)))
        };
        let Some((o, text)) = found else { return false };
        self.select_ids(ev.page, vec![o]);
        out.edit_text = Some((o, text));
        true
    }

    /// Changes the text of a free text object. `arg`: first line the object number, then the new text.
    pub fn commit_text_edit(&mut self, arg: &str) -> Result<i64, String> {
        let (idx, text) = arg.split_once('\n').ok_or("Kein Text angegeben.")?;
        let idx = crate::plant::inspector::obj_of(idx).ok_or("Ungültiges Textobjekt.")?;
        let page = self.view.sel_page();
        if text.trim().is_empty() {
            return Err("Der Text ist leer. Zum Entfernen den Text löschen (Entf).".into());
        }
        let old = {
            let m = self.doc.model(page).ok_or("Kein Blatt gewählt.")?;
            let t = match m.what(idx) {
                kxmodel::What::Text(k) if !self.doc.locked_set(page).contains(&idx) => m.texts.get(*k),
                _ => None,
            };
            t.ok_or("Dieses Objekt ist kein änderbarer Text.")?.text.clone()
        };
        if old == text.trim_end() {
            return Err("Der Text ist unverändert.".into());
        }
        self.doc.edit(page, |s| kxsdk::api::ops::set_text(s, page, idx, text.trim_end()))?;
        self.select_ids(page, vec![idx]);
        Ok(page)
    }

    /// Wire with the typed length from the last point in the direction of the pointer (rounded in the mode).
    pub(crate) fn line_by_length(&mut self, page: i64, a: P, out: &mut InputOut) {
        let typed = std::mem::take(&mut self.tool.line_len);
        let Some(len) = crate::base::num::parse_f64(&typed) else { return };
        if len <= 0.0 {
            self.set_message("Die Länge muss grösser als null sein.");
            return;
        }
        let c = self.tool.line_cursor;
        let ang = (c[1] - a[1]).atan2(c[0] - a[0]);
        let ang = match self.tool.line_mode {
            LineMode::Free => ang,
            LineMode::Deg45 => (ang / std::f64::consts::FRAC_PI_4).round() * std::f64::consts::FRAC_PI_4,
            _ => (ang / std::f64::consts::FRAC_PI_2).round() * std::f64::consts::FRAC_PI_2,
        };
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let end = [round(a[0] + len * ang.cos()), round(a[1] + len * ang.sin())];
        let like = self.tool.line_like;
        let dots = crate::base::settings::auto_dots();
        if let Err(e) = self.doc.edit(page, |s| Ok(kxsdk::api::ops::add_wires_like(s, page, &[(a, end)], like, dots))) {
            self.set_message(e.to_string());
            return;
        }
        out.committed = Some(self.doc.gen);
        self.tool.line_trail.push((page, a, self.doc.step_mark()));
        self.tool.line_from = Some((page, end));
        out.snap = Some(end);
        self.set_message(format!("Leitung {} pt gezeichnet, weiter tippen oder klicken.", kxmodel::num::fmt_num(len)));
    }
}

#[cfg(test)]
mod tests {
    use crate::workspace::Workspace;

    /// A text command without an open schematic reports an error instead of crashing.
    #[test]
    fn commit_text_without_schema_is_an_error() {
        let mut w = Workspace::default();
        w.tool.text_at = Some((1, [0.0, 0.0]));
        let e = w
            .commit_text(
                "12
Hallo",
            )
            .unwrap_err();
        assert!(e.contains("Kein Schema"), "{e}");
    }
}
