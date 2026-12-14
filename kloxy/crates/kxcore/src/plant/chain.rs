//! Unit chain: from a unit in the principle diagram draw its branch in the circuit diagram in one step, as in the
//! reference project one column per sensor:
//!
//! ```text
//!   terminals  -260X1 1 2 3      (field branch: terminal line, cable, field device, wires)
//!   cable      -260W1
//!   device     -260B1  tx1 plant "Lüftung Sporthalle", tx2 function "AUL Temperatur", tx3 AKS "L01.TF11"
//!   principle  the symbol on the principle page becomes a part symbol of -260B1 (tag, location, type, AKS in its fields)
//! ```
//!
//! Use: select a principle symbol (or an open unit in "Zu platzieren"), `pr.chain` starts the field branch tool with
//! the fitting field device (letter of the principle symbol, `geraet=` picks another); the click on the electrical page
//! places everything as one undo step. The project's rule gives the tags afterwards (by path: `-12B3`), the principle
//! symbol shows them too.
//!
//! With `blatt=;x=;y=` `pr.chain` places the chain right away (AI, tests).
//!
//! PLC box: if the schematic has PLC cards in EWF's own representation (`MMod_D` with channel rows), the chain places a
//! box (`LAbb_inp`) above the branch and links it with a free channel row of the fitting kind (sensor AI, actuator AO,
//! motor DO); `kanal=AS2.Slot02.AI04` picks the channel, `sps=nein` leaves the box out. The drawing steps are in
//! `kxplant::chain`.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxewf::draw::P;
use kxewf::library::SymbolFile;
use kxmodel::edit::EditError;
use kxplant::chain::{self as ch, ChainSrc};
use kxsdk::principle::{label, view};
use std::rc::Rc;

impl Workspace {
    /// The principle symbol of the chain: `prinzip=page:sym`, `aks=` (symbol with this AKS on a principle page), else the
    /// selection.
    fn chain_symbol(&mut self, args: &[(String, String)]) -> Result<(i64, kxmodel::PlacementId), String> {
        if let Some(v) = get(args, &["prinzip", "symbol"]) {
            let (a, b) = v.split_once(':').ok_or("prinzip=Blatt:Symbol (z.B. prinzip=40:41).")?;
            return Ok((a.trim().parse().map_err(|_| "Blattnummer fehlt.")?, b.trim().parse().map_err(|_| "Symbolnummer fehlt.")?));
        }
        if let Some(aks) = get(args, &["aks"]).map(str::trim).filter(|a| !a.is_empty()) {
            let s = self.doc.store().ok_or("Kein Schema geöffnet.")?;
            if let Some(l) = self.doc.plant_model().and_then(|p| p.princ_labels.iter().find(|l| !l.native && l.aks.eq_ignore_ascii_case(aks))) {
                return Ok((l.page, l.sym));
            }
            for p in s.devices().placements() {
                if p.text(3).eq_ignore_ascii_case(aks) && p.page != 0 && s.is_principle(p.page) {
                    return Ok((p.page, p.id));
                }
            }
            return Err(format!("Kein Prinzip-Symbol mit der AKS {aks}."));
        }
        let d = self.device_detail().ok_or("Erst ein Symbol im Prinzipschema wählen.")?;
        Ok((d.page, d.sym))
    }

    /// Prepares the chain: determines principle symbol, AKS, texts and field device and starts the field branch tool. Returns
    /// the message and the symbol id of the ghost.
    pub fn start_chain(&mut self, arg: Option<&str>) -> Result<(String, String), String> {
        let args = parse_args(arg);
        self.doc.ensure_kp();
        let (page, sym) = self.chain_symbol(&args)?;
        let s = self.doc.store().ok_or("Kein Schema geöffnet.")?;
        if !s.is_principle(page) {
            return Err("Das Symbol steht nicht auf einem Prinzipblatt.".into());
        }
        let devs = s.devices();
        let r = devs.placement(sym).ok_or("Symbol nicht gefunden.")?;
        if let Some(m) = r.master {
            let tag = s.tag_of(m, label::page_of_sym_pub(s, m));
            return Err(format!("Das Symbol gehört schon zu {tag}."));
        }
        if r.role == kxmodel::Role::Main {
            return Err("Das ist ein Gerät, kein Prinzip-Symbol.".into());
        }
        let plant = self.doc.plant_model().cloned().unwrap_or_default();
        let label = plant.princ_labels.iter().find(|l| l.page == page && l.sym == sym && !l.native);
        let aks = get(&args, &["aks"])
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .or_else(|| label.map(|l| l.aks.trim().to_string()).filter(|a| !a.is_empty()))
            .unwrap_or_else(|| r.text(3).to_string());
        // plant: from the symbol, else from a device of the same plant (same AKS start), else the plant's name in the
        // project ("Neue Anlage": L01 = Lüftung Halle), else the title of the principle page
        let anl = aks.split('.').next().unwrap_or("").to_string();
        let tx1 = Some(r.text(1).to_string())
            .filter(|t| !t.is_empty())
            .or_else(|| {
                (!anl.is_empty())
                    .then(|| devs.placements().iter().filter(|x| x.text(3).to_uppercase().starts_with(&format!("{}.", anl.to_uppercase()))).map(|x| x.text(1).to_string()).find(|t| !t.is_empty()))
                    .flatten()
            })
            .or_else(|| {
                let k = self.doc.kp.as_ref()?;
                k.anlagen.iter().find(|(a, _)| !anl.is_empty() && a.trim().trim_start_matches('=').eq_ignore_ascii_case(&anl)).map(|(_, n)| n.trim().to_string()).filter(|n| !n.is_empty())
            })
            .or_else(|| s.sheets().into_iter().find(|x| x.number == page).map(|x| x.title.trim().to_string()).filter(|t| !t.is_empty()))
            .unwrap_or_default();
        let tx2 = Some(r.text(2).to_string()).filter(|t| !t.is_empty()).or_else(|| label::aggregate_for(&plant, &aks).map(|a| a.name.trim().to_string())).unwrap_or_default();
        // field device
        let idx = self.doc.book.index();
        let devs = kxsdk::wiring::feeder::field_devices(&idx);
        if devs.is_empty() {
            return Err("Keine Feldgeräte in den Bibliotheken.".into());
        }
        let device = match get(&args, &["geraet", "gerät", "device"]).map(str::trim).filter(|d| !d.is_empty()) {
            Some(d) => d.to_string(),
            None => {
                let letter = ch::device_letter(&r.symbol, &r.name);
                let pick = letter.and_then(|c| devs.iter().find(|d| d.kind.trim().ends_with(&format!("_{c}"))));
                pick.or(devs.first()).map(|d| d.name.trim().to_string()).unwrap_or_default()
            }
        };
        let what = if aks.is_empty() { r.name.clone() } else { aks.clone() };
        let (_, ghost) = self.start_feeder(&device)?;
        let device = self.tool.feeder().map(str::to_string).unwrap_or(device);
        let plc = !get(&args, &["sps", "plc"]).is_some_and(|v| matches!(v.trim().to_lowercase().as_str(), "nein" | "no" | "0" | "aus" | "false"));
        let channel = get(&args, &["kanal", "channel"]).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        self.tool.start_chain(ChainSrc { page, sym, aks: aks.clone(), texts: [tx1, tx2, aks], device: device.clone(), plc, channel });
        Ok((format!("KETTE {what}: {device}, auf dem Elektroblatt die Klemmenlinie wählen und klicken (Esc beendet)"), ghost))
    }

    /// Places the prepared chain at `at` on page `page`: field branch, texts on the device, principle symbol as part symbol of the
    /// device. One undo step; afterwards the select tool is active again.
    pub(crate) fn place_chain(&mut self, page: i64, at: P) -> Result<String, String> {
        let src = self.tool.chain().cloned().ok_or("Keine Kette vorbereitet.")?;
        if self.doc.is_principle_sheet(page) {
            return Err("Auf einem Blatt des Stromlaufplans klicken, nicht im Prinzipschema.".into());
        }
        // check the position before there is an undo step
        self.feeder_layout(page, &src.device, at)?;
        // on kloxy the steps below are one undo step of the project, on EWF a checkpoint and the sidecar
        let kloxy = self.doc.session.is_none();
        if !kloxy && self.doc.ensure_kp().is_none() {
            return Err("Das braucht ein geöffnetes Schema.".into());
        }
        // provide the PLC symbols (box) before the undo step: that reloads the libraries
        if src.plc && super::plc::native(self).is_some_and(|n| !n.cards.is_empty()) {
            if let Err(e) = crate::plant::plcdraw::ensure_symbols(self) {
                self.set_message(e);
            }
        }
        let before = self.doc.kp.as_ref().map(|k| k.plant.clone());
        let mark = self.doc.kloxy_mark();
        if !kloxy {
            self.doc.checkpoint();
            self.doc.mark_side();
        }
        let res = self.chain_steps(page, at, &src);
        match res {
            Ok(msg) => {
                self.tool.end_chain();
                if !kloxy {
                    crate::plant::io::kp_changed(self);
                }
                crate::plant::io::invalidate(self);
                self.doc.touch_all();
                Ok(msg)
            }
            Err(e) => {
                if kloxy {
                    // the feeder may be placed already: take its step back
                    if self.doc.kloxy_mark() != mark {
                        self.doc.rollback_kloxy();
                    }
                } else {
                    if let (Some(k), Some(b)) = (self.doc.kp.as_mut(), before) {
                        k.plant = b;
                    }
                    self.rollback();
                }
                Err(e)
            }
        }
    }

    fn chain_steps(&mut self, page: i64, at: P, src: &ChainSrc) -> Result<String, String> {
        // cores of the branch with their pin names (the same layout as `place_feeder`)
        let lay = self.feeder_layout(page, &src.device, at)?;
        let cores: Vec<(f64, String)> =
            lay.plan.xs.iter().map(|px| (*px, lay.paths.pins.iter().find(|q| ((lay.plan.device[0] + q.1[0]) - px).abs() < 0.01).map(|q| q.0.trim().to_string()).unwrap_or_default())).collect();
        let k = lay.plan.k;
        let kloxy = self.doc.session.is_none();
        let (_, placed) = self.place_feeder(page, &src.device, at, kloxy)?;
        // the new devices have their tags by path before they are linked and labelled, as a kloxy project has them after every edit
        let _ = self.doc.apply_tag_rule();
        if let Some(s) = self.doc.session.as_mut() {
            s.widen_group_bounds(page, &placed.objects);
        }
        let dev = {
            let s = self.doc.store().ok_or("Kein Schema geöffnet.")?;
            let d = view::model(s, page).ok_or("Blatt nicht geladen.")?;
            let devs = s.devices();
            d.devices
                .iter()
                .filter(|g| placed.objects.contains(&g.symbol))
                .filter_map(|g| g.placement)
                .find(|y| devs.placement(*y).is_some_and(ch::field_device))
                .ok_or("Das Feldgerät fehlt im Abgang.")?
        };
        // texts on the device, the principle symbol as part symbol of it, the supply cores: the step of the feeder goes on
        let supply = self
            .doc
            .edit_plant(page, true, |s, plant| {
                let refuse = |e: String| EditError::Refused(e);
                ch::label_device(s, page, dev, src).map_err(refuse)?;
                crate::plant::principle_marks::link_native(s, plant, src.page, src.sym, dev).map_err(refuse)?;
                Ok(ch::supply(s, page, k, &cores))
            })
            .map_err(|e| e.to_string())?
            .value;
        let what = if src.aks.is_empty() { String::new() } else { format!("{} ", src.aks) };
        let plc = if src.plc {
            // the box symbols are looked up before the edit: it holds the document
            let boxes: Vec<(&str, Rc<SymbolFile>)> =
                kxsdk::library::plc::BOXES.iter().filter_map(|id| self.doc.book.find(id).and_then(|info| self.doc.book.symbol(&info.path)).map(|f| (*id, f))).collect();
            let nat = super::plc::native(self).unwrap_or_default();
            self.doc
                .edit_plant(page, true, |s, _| {
                    ch::plc_box(s, &nat, &ch::Branch { page, k, cores: &cores, dev }, src, |id| boxes.iter().find(|b| b.0 == id).map(|b| b.1.clone())).map_err(EditError::Refused)
                })
                .map_err(|e| e.to_string())?
                .value
        } else {
            String::new()
        };
        Ok(format!(
            "Kette {what}gesetzt: Gerät {}, Kabel {}, Klemmen {} {}; mit dem Prinzip-Symbol (Blatt {}) verknüpft{supply}{plc}",
            placed.device_tag,
            placed.cable_tag,
            placed.strip_tag,
            placed.terminals.join(" "),
            src.page
        ))
    }
}

/// `pr.chain`: prepare the chain (tool with ghost) or place it right away with `blatt=;x=;y=`.
pub fn command(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let (msg, ghost) = match w.start_chain(arg) {
        Ok(v) => v,
        Err(e) => return out(w, false, e, vec![]),
    };
    let num = |k: &str| get(&args, &[k]).and_then(|v| v.trim().replace(',', ".").parse::<f64>().ok());
    let page = get(&args, &["blatt", "seite"]).and_then(|v| v.trim().parse::<i64>().ok());
    if let (Some(page), Some(x), Some(y)) = (page, num("x"), num("y")) {
        return match w.place_chain(page, [x, y]) {
            Ok(m) => out(w, true, m, vec![page]),
            Err(e) => {
                w.tool.end_chain();
                out(w, false, e, vec![])
            }
        };
    }
    let mut r = out(w, true, msg, vec![]);
    r.ghost = Some(ghost);
    r
}
