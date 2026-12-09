//! Werkzeuge: Symbol setzen, Einspeisung, Punkt, Text und Leitung nach Länge. Gehört zu `tools.rs` (Zustand, Fang,
//! Auswahl, Leitungswerkzeug und Verteilung der Eingaben); alles hier sind weitere Methoden von `Workspace`.

use crate::base::geometry::hit;
use crate::draw::tools::*;
use crate::workspace::Workspace;
use kxewf::draw::P;
use kxewf::session::default_line_style;
use kxmodel::edit::Edit;
use kxsdk::wiring::linemode::LineMode;

/// Lage eines Feldabgangs (siehe `Workspace::feeder_layout`).
pub(crate) struct FeederLayout {
    /// gefangener Zeiger: erste Ader auf der Klemmenlinie
    pub at: P,
    pub plan: kxsdk::wiring::feeder::Plan,
    /// die Klemmenlinie ist eine vorhandene Klemmenreihe
    pub row: bool,
    pub paths: std::rc::Rc<kxsdk::wiring::feeder::FieldPaths>,
}

/// Feldabgang-Werkzeug: was ein Klick jetzt setzte (Leitungen stehen in `InputOut::preview`).
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq)]
pub struct FeederPreview {
    /// Einfügepunkt des Feldgeräts (dort steht das Schattenbild)
    pub device: P,
    /// Klemmenlinie
    pub k: f64,
    /// Klemmen, von links nach rechts
    pub terms: Vec<P>,
    /// an einer vorhandenen Klemmenreihe ausgerichtet
    pub row: bool,
}

impl Workspace {
    // ---------------------------------------------------------------- Symbol setzen

    /// Platzier-Werkzeug mit diesem Symbol einschalten.
    pub fn start_place(&mut self, id: &str) -> Result<String, String> {
        let info = self.doc.book.find(id).ok_or_else(|| format!("Symbol „{id}“ nicht gefunden."))?;
        self.tool.cancel();
        self.tool.tool = Tool::Place;
        self.tool.place = Some(info.id.clone());
        // jedes Symbol beginnt ungedreht
        self.tool.place_rot = 0;
        self.tool.place_mirror = false;
        self.tool.place_geom = None;
        self.tool.place_auto = None;
        let n = self.doc.book.variants(&info.id).len();
        let tab = if n > 1 { format!(", Tab: Variante (eine von {n})") } else { String::new() };
        Ok(format!("SYMBOL {}, Position angeben{tab}, R dreht, Umschalt+R spiegelt, Alt: ohne Fang (Esc beendet)", info.name))
    }

    // ---------------------------------------------------------------- Feldabgang

    /// Feldabgang-Werkzeug mit diesem Gerät einschalten. Liefert Meldung und Symbol-Id des Geräts (Schattenbild).
    pub fn start_feeder(&mut self, device: &str) -> Result<(String, String), String> {
        let roles = self.doc.book.chosen_roles().clone();
        let idx = self.doc.book.index();
        let fp = kxsdk::wiring::feeder::resolve(&idx, &roles, device)?;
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
            // Vorschau == Klick: derselbe Plan (Klemmenlinie an der nächsten Klemmenreihe, Gerät in seinem Band darunter)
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
                // die Vorschau bleibt nach dem Klick stehen (sonst blinkte das Schattenbild bis zur nächsten Bewegung)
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

    /// Vorschau des Feldabgangs für den gefangenen Zeiger `c`: Marke auf der Klemmenlinie (als Einfügepunkt), Leitungen, Gerät, Klemmen.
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

    /// Lage eines Feldabgangs für den Zeiger `at`: die Klemmenlinie rastet auf eine vorhandene Klemmenreihe nahe `at` ein
    /// (höchstens 60 pt daneben), die erste Ader auf das 10-pt-Raster der Bibliotheksgeräte. Vorschau und Klick rechnen hiermit.
    pub(crate) fn feeder_layout(&mut self, page: i64, device: &str, at: P) -> Result<FeederLayout, String> {
        use kxsdk::wiring::feeder as fd;
        let fp = match &self.tool.feeder_paths {
            Some((n, fp)) if n == device => fp.clone(),
            _ => {
                let roles = self.doc.book.chosen_roles().clone();
                let fp = std::rc::Rc::new(fd::resolve(&self.doc.book.index(), &roles, device)?);
                self.tool.feeder_paths = Some((device.to_string(), fp.clone()));
                fp
            }
        };
        // ragt der Körper des Geräts über seine Anschlüsse hinaus (Fühler mit Anschlüssen im Kasten), steht es um so viel
        // tiefer: Kabel, Kabelkennzeichen und Gerätetexte liegen sonst übereinander
        let y0 = fp.pins.first().map(|p| p.1[1]).unwrap_or(0.0);
        // (2 pt Rand des Rahmens zählen nicht: Geräte mit den Anschlüssen oben bleiben, wo sie waren)
        let above = self.doc.book.symbol(&fp.device).map(|d| d.frame()).map(|f| (f[1] + f[3] - y0 - 2.0).max(0.0)).unwrap_or(0.0);
        let bands = fd::Bands { device: fd::DEVICE_DY + (above / 10.0).ceil() * 10.0, ..fd::Bands::default() };
        let s = self.doc.session.as_mut().ok_or("Kein Dokument geöffnet")?;
        s.ensure_loaded(page).map_err(|e| e.to_string())?;
        let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
        let hdr = doc.header();
        // Anschlüsse von Bibliotheksgeräten liegen im 10-pt-Raster vom Nullpunkt des Blatts
        let snap = |v: f64, z: f64| z + ((v - z) / 10.0).round() * 10.0;
        let minx = fp.pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min);
        let lx = snap(at[0], hdr.zero[0]);
        // dieselbe Regel wie `fd::snap_line` (nächste Klemmenreihe höchstens 60 pt daneben), die Reihen nur einmal gesucht
        let ly = snap(at[1], hdr.zero[1]);
        let near = fd::terminal_rows(doc).into_iter().map(|r| r.0).filter(|y| (y - ly).abs() <= 60.0).min_by(|a, b| (a - ly).abs().total_cmp(&(b - ly).abs()));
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

    /// Setzt einen Feldabgang nach `feeder_layout` (dieselbe Lage wie die Vorschau).
    /// Prüft alles vor dem Zeichnen, erst dann gibt es den Rückgängig-Schritt.
    /// `checkpoint`: eigener Rückgängig-Schritt (sonst gehört der Abgang zum Schritt des Aufrufers).
    pub(crate) fn place_feeder(&mut self, page: i64, device: &str, at: P, checkpoint: bool) -> Result<(String, kxsdk::wiring::feeder::Placed), String> {
        use kxsdk::wiring::feeder as fd;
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
        let syms = fd::FieldSyms { device: &dev, term_first: &sf, term_next: &sn, term_pe: sp.as_deref(), term_n: sno.as_deref(), cab_first: &cf, cab_next: &cn };
        if checkpoint {
            self.doc.checkpoint();
        }
        // nach Pfad gekennzeichnet: jeder Abgang hat seine eigene Leiste (wie im Referenzprojekt)
        let new_strip = self.doc.tag_rule_on();
        let s = self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
        let placed = fd::place(s, page, &pl, &names, &syms, true, new_strip);
        self.select_ids(page, placed.objects.clone());
        Ok((format!("Feldabgang {} gesetzt: Klemmen {} {}, Kabel {}, Gerät {}", fp.name, placed.strip_tag, placed.terminals.join(" "), placed.cable_tag, placed.device_tag), placed))
    }

    // ---------------------------------------------------------------- Punkt

    pub(crate) fn input_point(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        let (c, _) = self.snap_point(ev.page, raw, ev.tol);
        match ev.kind.as_str() {
            "move" => out.snap = Some(c),
            "down" => {
                self.doc.checkpoint();
                if crate::base::edits::apply(self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug"), ev.page, |sheet| Edit::AddJunction { sheet, at: c })
                    .is_ok()
                {
                    self.doc.touch(ev.page);
                    out.committed = Some(self.doc.gen);
                } else {
                    self.doc.drop_checkpoint();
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

    /// Text an der gewählten Stelle einfügen. `arg`: erste Zeile die Schriftgrösse, danach der Text.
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
        if self.doc.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.doc.checkpoint();
        let r = crate::base::edits::apply(self.doc.session.as_mut().expect("Schema offen: oben geprüft"), page, |sheet| Edit::AddText { sheet, at, text: text.trim_end().to_string(), size });
        if r.is_err() {
            self.doc.drop_checkpoint();
            return Err("Text einfügen nicht möglich.".into());
        }
        self.tool.text_at = None;
        self.doc.touch(page);
        Ok(page)
    }

    // ---------------------------------------------------------------- Text ändern

    /// Doppelklick auf einen freien Text: wählt ihn und meldet Text und Objekt für den Dialog. `true` = übernommen.
    pub(crate) fn edit_text_at(&mut self, ev: &InputEv, out: &mut InputOut) -> bool {
        let items = self.doc.page_items(ev.page);
        let found = {
            let Some(m) = self.doc.session.as_ref().and_then(|s| s.model(ev.page)) else { return false };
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

    /// Text eines freien Textobjekts ändern. `arg`: erste Zeile die Objektnummer, danach der neue Text.
    pub fn commit_text_edit(&mut self, arg: &str) -> Result<i64, String> {
        let (idx, text) = arg.split_once('\n').ok_or("Kein Text angegeben.")?;
        let idx = crate::plant::inspector::obj_of(idx).ok_or("Ungültiges Textobjekt.")?;
        let page = self.view.sel_page();
        if text.trim().is_empty() {
            return Err("Der Text ist leer. Zum Entfernen den Text löschen (Entf).".into());
        }
        let old = {
            let m = self.doc.session.as_ref().and_then(|s| s.model(page)).ok_or("Kein Blatt gewählt.")?;
            let t = match m.what(idx) {
                kxmodel::What::Text(k) if !self.doc.locked_set(page).contains(&idx) => m.texts.get(*k),
                _ => None,
            };
            t.ok_or("Dieses Objekt ist kein änderbarer Text.")?.text.clone()
        };
        if old == text.trim_end() {
            return Err("Der Text ist unverändert.".into());
        }
        self.doc.checkpoint();
        if let Err(e) = crate::base::edits::set_text(self.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"), page, idx, text.trim_end()) {
            self.doc.drop_checkpoint();
            return Err(e.to_string());
        }
        self.select_ids(page, vec![idx]);
        self.doc.touch(page);
        Ok(page)
    }

    /// Leitung mit der getippten Länge vom letzten Punkt aus in Richtung des Zeigers (im Modus gerundet).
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
        self.doc.checkpoint();
        let style = self.tool.line_style.clone().unwrap_or_else(default_line_style);
        if crate::base::settings::auto_dots() {
            crate::base::edits::add_wire(self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug"), page, a, end, Some(&style));
        } else {
            self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug").add_line(page, a, end, &style);
        }
        self.doc.touch(page);
        out.committed = Some(self.doc.gen);
        self.tool.line_trail.push((page, a, self.doc.step_mark()));
        self.tool.line_from = Some((page, end));
        out.snap = Some(end);
        self.set_message(format!("Leitung {} pt gezeichnet, weiter tippen oder klicken.", kxewf::num::fmt_num(len)));
    }
}

#[cfg(test)]
mod tests {
    use crate::workspace::Workspace;

    /// Ein Textbefehl ohne offenes Schema meldet einen Fehler, statt abzustürzen.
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
