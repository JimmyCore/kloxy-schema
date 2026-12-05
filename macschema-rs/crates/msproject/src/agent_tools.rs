//! Agent tools without a window: what the AI agents may do on an open document.
//!
//! Everything an agent draws is a *proposal*: the first drawing tool takes a
//! snapshot of the project, the changes go into the live document (so they
//! are visible), and the user accepts (one undo step) or discards
//! (snapshot restored). Existing objects may be deleted, moved or retexted
//! when the user asks for it – also only as part of the proposal.
//!
//! [`run_tool`] is a plain function over a [`ToolCtx`] (session, symbol index,
//! proposal state). The editor builds the context from its document state, calls
//! `run_tool` and afterwards does the UI side (redraw, selection, status texts).
//! Tool names, parameters, result JSON and error messages are what the models know:
//! do not change them casually.

use msformat::library::{Library, SymbolFile};
use msformat::model::Slot;
use msformat::session::{default_line_style, Session};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

mod pagesummary;
mod proposal;
mod symindex;
pub use pagesummary::{page_summary, page_view, View};
pub use proposal::{gate_snapshot, Proposal};
pub use symindex::{build_sym_index, cached_symbol, find_symbol, sym_index, SymInfo};

/// Everything a tool call works on. Built by the editor from its document state.
pub struct ToolCtx<'a> {
    pub session: &'a mut Option<Session>,
    pub libs: &'a [Library],
    pub symbols: &'a mut HashMap<PathBuf, Option<Rc<SymbolFile>>>,
    pub index: &'a mut Option<Rc<Vec<SymInfo>>>,
    pub proposal: &'a mut Option<Proposal>,
    /// chat session that calls the tool, its agent name, the page it works on
    pub session_id: u64,
    pub agent: String,
    pub page: i64,
    /// snap grid for coordinates
    pub grid: f64,
    /// output: the document was changed (editor: redraw, caches)
    pub changed: bool,
    /// output: the editor's selection refers to objects that moved or vanished
    pub clear_selection: bool,
    /// output: the agent created a page and works on it from now on (`add_page`)
    pub switched_page: Option<i64>,
    /// the company standard (plan F2), for the standard tools and the gate; `None` = none set up
    pub standard: Option<crate::standard::Standard>,
    /// Blattaufbau des Projekts (Höhe je Geräteart): die Zeichenwerkzeuge setzen Symbole darauf; `None` = frei wie genannt
    pub layout: Option<crate::aufbau::Aufbau>,
}

/// `Ok((result for the model, one line for the chat))` or `Err(message for the model)`.
pub type ToolResult = Result<(Value, String), String>;

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn num(v: &Value, k: &str) -> Result<f64, String> {
    v.get(k).and_then(|x| x.as_f64()).ok_or_else(|| format!("Parameter '{k}' fehlt oder ist keine Zahl"))
}

fn text_of(v: &Value, k: &str) -> Result<String, String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from).filter(|s| !s.trim().is_empty()).ok_or_else(|| format!("Parameter '{k}' fehlt oder ist leer"))
}

impl ToolCtx<'_> {
    fn index(&mut self) -> Rc<Vec<SymInfo>> {
        sym_index(self.index, self.libs)
    }

    /// Legt den Vorschlag dieser Sitzung an (Schnappschuss, Ausgangsbefunde des Tors), falls es noch keinen gibt.
    pub fn ensure_proposal(&mut self) -> Result<(), String> {
        if let Some(p) = &*self.proposal {
            return if p.session_id == self.session_id { Ok(()) } else { Err(format!("Ein anderer Vorschlag ({}) ist offen. Der Nutzer muss ihn zuerst übernehmen oder verwerfen.", p.agent)) };
        }
        let page = self.page;
        let s = self.session.as_mut().ok_or("Kein Dokument geöffnet")?;
        s.ensure_loaded(page).map_err(|e| e.to_string())?;
        let base_len = s.doc(page).map(|d| d.objects.len()).ok_or("Blatt nicht gefunden")?;
        let base = s.snapshot();
        let (base_findings, base_standard) = gate_snapshot(s, self.standard.as_ref(), self.libs);
        let base_pages = s.page_list().into_iter().map(|p| p.0).collect();
        *self.proposal =
            Some(Proposal { session_id: self.session_id, agent: self.agent.clone(), page, base, base_len, base_findings, base_standard, base_pages, copied: Vec::new(), removed: 0, modified: 0 });
        Ok(())
    }

    fn within_paper(&self, x: f64, y: f64) -> Result<(), String> {
        within_paper(self.session.as_ref(), self.page, x, y)
    }
}

/// Runs one tool call.
pub fn run_tool(ctx: &mut ToolCtx, name: &str, input: &Value) -> ToolResult {
    let page = ctx.page;
    match name {
        "list_pages" => {
            let s = ctx.session.as_ref().ok_or("Kein Dokument geöffnet")?;
            let v: Vec<Value> = s.page_list().into_iter().map(|(n, t)| json!({"page": n, "title": t})).collect();
            Ok((json!(v), "Blattliste gelesen".into()))
        }
        "get_page" => {
            let p = input.get("page").and_then(|x| x.as_i64()).unwrap_or(page);
            let view = View::from_input(input)?;
            let what = match (view.area.is_some(), view.overview) {
                (_, true) => "Übersicht",
                (true, false) => "Ausschnitt",
                _ => "gelesen",
            };
            page_view(ctx.session.as_mut(), p, &view).map(|v| (v, format!("Blatt {p} {what}")))
        }
        "search_symbols" => {
            let q = text_of(input, "query")?.to_lowercase();
            let words: Vec<&str> = q.split_whitespace().collect();
            let idx = ctx.index();
            if idx.is_empty() {
                return Err("Keine Symbolbibliothek geladen (Datei > Symbolbibliothek hinzufügen)".into());
            }
            let hits: Vec<Value> = idx
                .iter()
                .filter(|s| {
                    let hay = format!("{} {} {}", s.id, s.name, s.kind).to_lowercase();
                    words.iter().all(|w| hay.contains(w))
                })
                .take(20)
                .map(|s| json!({"id": s.id, "name": s.name, "kind": s.kind, "device": s.device, "pins": s.pins.len()}))
                .collect();
            let n = hits.len();
            Ok((json!(hits), format!("Symbole gesucht: „{q}“ ({n})")))
        }
        "get_symbol" => {
            let id = text_of(input, "symbol_id")?;
            let idx = ctx.index();
            let s = idx.iter().find(|s| s.id.eq_ignore_ascii_case(&id)).ok_or_else(|| format!("Symbol '{id}' nicht gefunden"))?;
            let pins: Vec<Value> = s.pins.iter().map(|(t, p)| json!({"text": t, "dx": r1(p[0]), "dy": r1(p[1])})).collect();
            Ok((json!({"id": s.id, "name": s.name, "kind": s.kind, "device": s.device, "frame": s.frame.map(r1), "pins": pins}), format!("Symbol {} gelesen", s.id)))
        }
        "check_consistency" => {
            let std = ctx.standard.clone();
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let (set, _) = gate_snapshot(s, None, ctx.libs);
            // what the gate before accepting would block: consistency, connections, standard
            let new: Vec<String> = match ctx.proposal.as_ref() {
                Some(p) => p.new_findings(s, std.as_ref(), ctx.libs),
                None => Vec::new(),
            };
            // Blattaufbau: was der Vorschlag neu gezeichnet hat und nicht auf der Höhe seiner Art liegt (sperrt nicht,
            // gehört aber korrigiert)
            let layout: Vec<Value> = match (ctx.layout.as_ref(), ctx.proposal.as_ref()) {
                (Some(l), Some(p)) => s
                    .doc(p.page)
                    .map(|d| crate::aufbau::check(l, d, p.base_len).into_iter().take(12).map(|(h, t)| json!({"handle": msformat::model::handle_at(d, h), "text": t})).collect())
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let mut line =
                if new.is_empty() { "Konsistenz geprüft: ok".to_string() } else { format!("Konsistenz geprüft: {} {}", new.len(), if new.len() == 1 { "neuer Befund" } else { "neue Befunde" }) };
            let mut v = json!({"total_findings": set.len(), "new_findings": new});
            if !layout.is_empty() {
                line.push_str(&format!(", {} neben dem Blattaufbau", layout.len()));
                v["layout_findings"] = json!(layout);
                v["layout_note"] = json!("Diese Symbole liegen nicht auf der Höhe ihrer Art. Verschiebe sie mit move_objects (dy bis zur richtigen Höhe), ausser der Auftrag verlangt die Lage.");
            }
            Ok((v, line))
        }
        "list_field_devices" => {
            let idx = ctx.index();
            let devs = crate::feldabgang::field_devices(&idx);
            if devs.is_empty() {
                return Err("Keine Feldgeräte in den Bibliotheken (Einstellungen › Firmenstandard › Symbolstil › Kasten-Bibliothek anlegen)".into());
            }
            let b = ctx.standard.as_ref().map(|s| s.bands).unwrap_or_default();
            let v: Vec<Value> = devs
                .iter()
                .map(|s| {
                    let minx = s.pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min);
                    json!({"device": s.name.trim(), "kind": s.kind.trim(), "conductors": s.pins.len(), "pins": s.pins.iter().map(|p| json!({"name": p.0, "dx": r1(p.1[0] - minx)})).collect::<Vec<_>>()})
                })
                .collect();
            let n = v.len();
            Ok((
                json!({"devices": v, "bands": {"cable_below_terminals": b.cable, "device_below_terminals": b.device}, "note": "dx = Abstand der Ader von der linken Ader (place_field_feeder 'x' ist die x-Lage der linken Ader)."}),
                format!("Feldgeräte gelesen ({n})"),
            ))
        }
        "place_field_feeder" => {
            ctx.ensure_proposal()?;
            let device = text_of(input, "device")?;
            let x = num(input, "x")?;
            let y_in = input.get("y").and_then(|v| v.as_f64());
            let free = input.get("free").and_then(|v| v.as_bool()).unwrap_or(false);
            let idx = ctx.index();
            let roles = ctx.standard.as_ref().map(|s| s.symbol_roles.clone()).unwrap_or_default();
            let fp = crate::feldabgang::resolve(&idx, &roles, &device)?;
            let loaded = |ctx: &mut ToolCtx, p: &Path| cached_symbol(ctx.symbols, p).ok_or_else(|| format!("Symbol {} ist defekt", p.display()));
            let sym_device = loaded(ctx, &fp.device)?;
            let (sf, sn, cf, cn) = (loaded(ctx, &fp.term_first)?, loaded(ctx, &fp.term_next)?, loaded(ctx, &fp.cab_first)?, loaded(ctx, &fp.cab_next)?);
            let sp = match &fp.term_pe {
                Some(p) => Some(loaded(ctx, p)?),
                None => None,
            };
            let sno = match &fp.term_n {
                Some(p) => Some(loaded(ctx, p)?),
                None => None,
            };
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            s.ensure_loaded(page).map_err(|e| e.to_string())?;
            // Blattaufbau dieses Blatts (Klemmenlinie, Kabel und Gerät darunter)
            let lay = ctx.layout.as_ref().and_then(|l| s.doc(page).map(|d| l.for_page(d)));
            let head = s.doc(page).map(|d| d.header()).ok_or("Blatt nicht gefunden")?;
            let (zero, minx) = (head.zero, fp.pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min));
            // Anschlüsse von Bibliotheksgeräten liegen im 10-pt-Raster vom Nullpunkt des Blatts
            let snap = |v: f64, z: f64| z + ((v - z) / 10.0).round() * 10.0;
            let lx = snap(x, zero[0]);
            // Klemmenlinie: die des Blattaufbaus; eine andere Höhe nur mit free=true (bewusste zweite Reihe) oder ohne Aufbau
            let line_y = lay.as_ref().map(|l| l.y(&head, crate::aufbau::Band::Terminals));
            let k = match (line_y, y_in) {
                (Some(l), Some(y)) if free => s.doc(page).map(|d| crate::feldabgang::snap_line(d, [lx, snap(y, zero[1])])).unwrap_or(l),
                (Some(l), _) => l,
                (None, Some(y)) => s.doc(page).map(|d| crate::feldabgang::snap_line(d, [lx, snap(y, zero[1])])).ok_or("Blatt nicht gefunden")?,
                (None, None) => return Err("Parameter 'y' fehlt (Höhe der Klemmenlinie)".into()),
            };
            // Bänder: Firmenstandard, sonst der Blattaufbau, sonst wie im Schema gezeichnet (dieses Blatt oder die Nachbarn)
            let bands = match (ctx.standard.as_ref(), lay.as_ref()) {
                (Some(st), _) => st.bands,
                (None, Some(l)) => l.bands_at(&head, k),
                (None, None) => crate::feldabgang::page_layout(s, page).and_then(|l| l.1).unwrap_or_default(),
            };
            let mut pl = crate::feldabgang::plan(&fp.pins, lx - minx, k, &bands)?;
            // ohne Stummel (Typicals): die Leitungen beginnen an den Klemmen, es bleibt kein offenes Ende
            let stub = input.get("stub").and_then(|v| v.as_bool()).unwrap_or(true);
            if !stub {
                for w in pl.wires.iter_mut() {
                    w.0[1] = k;
                }
            }
            let lowest = k - bands.device - 60.0;
            within_paper(Some(&*s), page, lx, k + crate::feldabgang::STUB)?;
            within_paper(Some(&*s), page, lx, lowest)?;
            let names: Vec<String> = pl.xs.iter().map(|px| fp.pins.iter().find(|p| ((pl.device[0] + p.1[0]) - px).abs() < 0.01).map(|p| p.0.trim().to_string()).unwrap_or_default()).collect();
            let syms = crate::feldabgang::FieldSyms { device: &sym_device, term_first: &sf, term_next: &sn, term_pe: sp.as_deref(), term_n: sno.as_deref(), cab_first: &cf, cab_next: &cn };
            let placed = crate::feldabgang::place(s, page, &pl, &names, &syms, true, false);
            let handle = s.doc(page).and_then(|d| msformat::model::handle_at(d, placed.range.start));
            ctx.changed = true;
            let conductors: Vec<Value> = pl.xs.iter().zip(&names).map(|(px, n)| json!({"name": n, "x": r1(*px), "stub_top_y": r1(k + crate::feldabgang::STUB)})).collect();
            let line =
                format!("Feldabgang {} gesetzt (Klemmenlinie y {}): {} {}, Kabel {}, Gerät {}", fp.name, r1(k), placed.strip_tag, placed.terminals.join(" "), placed.cable_tag, placed.device_tag);
            Ok((
                json!({
                    "handle": handle,
                    "terminal_line_y": r1(k), "terminals": placed.terminals, "terminal_strip": placed.strip_tag, "cable": placed.cable_tag, "device_tag": placed.device_tag,
                    "conductors": conductors,
                    "note": "Die Leitungen enden oben auf stub_top_y. Mit draw_wire bis dorthin anschliessen (Ende exakt auf x der Ader und stub_top_y). Klemmen, Kabel, Gerät und Leitungen stehen schon und sind nummeriert.",
                }),
                line,
            ))
        }
        "check_standard" => {
            let std = ctx.standard.clone().ok_or("Kein Firmenstandard eingerichtet (Einstellungen › Firmenstandard)")?;
            let p = input.get("page").and_then(|x| x.as_i64()).unwrap_or(page);
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            s.ensure_loaded(p).map_err(|e| e.to_string())?;
            let find = |id: &str| find_symbol(ctx.libs, id);
            let found: Vec<crate::standard::StdFinding> = crate::standard::check_with(&std, s, &find).into_iter().filter(|f| f.page == p).collect();
            let doc = s.doc(p).ok_or("Blatt nicht gefunden")?;
            let f: Vec<Value> = found
                .into_iter()
                .map(|f| {
                    let handles: Vec<u64> = f.objs.iter().filter_map(|i| msformat::model::handle_at(doc, *i)).collect();
                    json!({"rule": f.rule.name(), "text": f.text, "fixable": matches!(f.fix, Some(crate::standard::StdFix::Styles { .. }) | Some(crate::standard::StdFix::Moves { .. }) | Some(crate::standard::StdFix::SymbolStyle { .. })), "handles": handles})
                })
                .collect();
            let n = f.len();
            Ok((
                json!({"page": p, "standard": format!("{} Version {}", std.name, std.version), "findings": f}),
                if n == 0 { format!("Firmenstandard geprüft, Blatt {p}: ok") } else { format!("Firmenstandard geprüft, Blatt {p}: {n} {}", if n == 1 { "Abweichung" } else { "Abweichungen" }) },
            ))
        }
        "fix_standard" => {
            ctx.ensure_proposal()?;
            let std = ctx.standard.clone().ok_or("Kein Firmenstandard eingerichtet (Einstellungen › Firmenstandard)")?;
            let rule = input.get("rule").and_then(|x| x.as_str()).map(|r| r.trim().to_lowercase()).filter(|r| !r.is_empty());
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let find = |id: &str| find_symbol(ctx.libs, id);
            let fixes: Vec<crate::standard::StdFix> = crate::standard::check_with(&std, s, &find)
                .into_iter()
                .filter(|f| f.page == page && rule.as_ref().map(|r| f.rule.name().to_lowercase() == *r).unwrap_or(true))
                .filter_map(|f| f.fix)
                .filter(|f| !matches!(f, crate::standard::StdFix::TagProfile(_)))
                .collect();
            if fixes.is_empty() {
                return Ok((json!({"applied": 0}), "Standard: nichts zu korrigieren".into()));
            }
            let (n, errors) = crate::standard::apply_fixes_with(s, &fixes, &crate::standard::follow_route, true, &find).map_err(|e| e.to_string())?;
            if let Some(p) = ctx.proposal.as_mut() {
                p.modified += n;
            }
            ctx.changed = true;
            ctx.clear_selection = true;
            Ok((json!({"applied": n, "not_applied": errors, "note": "Ersetzte Symbole haben neue Handles, die übrigen bleiben gültig."}), format!("Standard angewendet: {n} Änderungen")))
        }
        "place_symbol" => {
            ctx.ensure_proposal()?;
            let id = text_of(input, "symbol_id")?;
            let (x, y) = (num(input, "x")?, num(input, "y")?);
            let grid = ctx.grid;
            let idx = ctx.index();
            let info = idx.iter().find(|s| s.id.eq_ignore_ascii_case(&id)).ok_or_else(|| format!("Symbol '{id}' nicht gefunden. Erst search_symbols verwenden."))?;
            // Raster des Blatts: ab seinem Nullpunkt (wie die Pakete und Feldabgänge), sonst liegen Anschlüsse 4 pt daneben
            let zero = ctx.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header().zero).ok_or("Blatt nicht gefunden")?;
            let snap = |v: f64, z: f64| z + ((v - z) / grid).round() * grid;
            let (x, mut y) = (snap(x, zero[0]), snap(y, zero[1]));
            // Blattaufbau: Symbole mit fester Höhe (Klemmen, Kabel, Feldgeräte, Schutz, Schütze, SPS-Kanäle) kommen auf
            // die Höhe ihrer Art, egal welche das Modell nennt; free=true lässt die genannte Höhe
            let free = input.get("free").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut moved: Option<String> = None;
            if !free {
                let want = match (ctx.layout.as_ref(), ctx.session.as_ref().and_then(|s| s.doc(page))) {
                    (Some(l), Some(d)) => l.place_y(d, &info.kind, y),
                    _ => None,
                };
                if let Some((w, band)) = want {
                    if (w - y).abs() > 0.5 {
                        moved = Some(format!("y {} → {}: {} liegen nach dem Blattaufbau auf y {}. Schliesse an den zurückgegebenen Anschlusspunkten an.", r1(y), r1(w), band.name(), r1(w)));
                        y = w;
                    }
                }
            }
            ctx.within_paper(x, y)?;
            let sym = cached_symbol(ctx.symbols, &info.path).ok_or_else(|| format!("Symbol '{id}' ist defekt"))?;
            let tag = input.get("tag").and_then(|t| t.as_str()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let tag = tag.map(|t| if t.starts_with(['-', '=', '+']) { t } else { s.tag_text(&t) });
            let range = s.place_symbol(page, &sym, [x, y], tag.as_deref()).ok_or("Symbol konnte nicht platziert werden")?;
            let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
            let m = msformat::model::sheet(doc);
            let dev = m.devices.iter().find(|d| d.id == range.start.eid(&m)).cloned().ok_or("Symbol konnte nicht platziert werden")?;
            let pins: Vec<Value> = dev.pins.iter().map(|p| json!({"text": p.name, "x": r1(p.at[0]), "y": r1(p.at[1])})).collect();
            let (ken, bb) = (dev.tag(), dev.bbox);
            ctx.changed = true;
            let line = format!("{} {} platziert ({}, {})", info.id, ken, x, y);
            let mut v = json!({"handle": msformat::model::handle(dev.id), "tag": ken, "bbox": bb.map(|b| b.map(r1)), "pins": pins});
            if let Some(m) = moved {
                v["moved"] = json!(m);
            }
            Ok((v, line))
        }
        "draw_wire" => {
            ctx.ensure_proposal()?;
            let pts: Vec<[f64; 2]> = input
                .get("points")
                .and_then(|p| p.as_array())
                .ok_or("Parameter 'points' fehlt")?
                .iter()
                .map(|p| {
                    let a = p.as_array().filter(|a| a.len() == 2).ok_or("Jeder Punkt braucht genau [x, y]")?;
                    Ok::<[f64; 2], &str>([a[0].as_f64().ok_or("Koordinate keine Zahl")?, a[1].as_f64().ok_or("Koordinate keine Zahl")?])
                })
                .collect::<Result<_, _>>()?;
            if pts.len() < 2 {
                return Err("Mindestens zwei Punkte nötig".into());
            }
            for w in pts.windows(2) {
                let (dx, dy) = ((w[1][0] - w[0][0]).abs(), (w[1][1] - w[0][1]).abs());
                if dx > 0.01 && dy > 0.01 {
                    return Err(format!("Segment ({}, {}) → ({}, {}) ist nicht rechtwinklig", w[0][0], w[0][1], w[1][0], w[1][1]));
                }
            }
            for p in &pts {
                ctx.within_paper(p[0], p[1])?;
            }
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let mut n = 0;
            for w in pts.windows(2) {
                if w[0] != w[1] {
                    s.add_line(page, w[0], w[1], &default_line_style());
                    n += 1;
                }
            }
            ctx.changed = true;
            Ok((json!({"segments": n}), format!("Leitung gezeichnet ({n} Segmente)")))
        }
        "add_junction" => {
            ctx.ensure_proposal()?;
            let (x, y) = (num(input, "x")?, num(input, "y")?);
            ctx.within_paper(x, y)?;
            ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?.add_point(page, [x, y]);
            ctx.changed = true;
            Ok((json!({"ok": true}), format!("Verbindungspunkt ({x}, {y})")))
        }
        "add_text" => {
            ctx.ensure_proposal()?;
            let (x, y) = (num(input, "x")?, num(input, "y")?);
            let text = text_of(input, "text")?;
            let size = input.get("size").and_then(|s| s.as_f64()).unwrap_or(10.0).clamp(4.0, 72.0);
            ctx.within_paper(x, y)?;
            ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?.add_text(page, [x, y], &text, size);
            ctx.changed = true;
            Ok((json!({"ok": true}), format!("Text „{}“", text.replace('\n', " "))))
        }
        "set_device_tag" => {
            ctx.ensure_proposal()?;
            let handle = input.get("handle").and_then(|h| h.as_u64()).ok_or("Parameter 'handle' fehlt")?;
            let tag = text_of(input, "tag")?;
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let tag = if tag.starts_with(['-', '=', '+']) { tag } else { s.tag_text(&tag) };
            let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
            let m = msformat::model::sheet(doc);
            let dev = msformat::model::from_handle(handle).and_then(|id| m.device_of(id)).ok_or("Handle ist kein Gerät")?;
            let idx = dev.text(&kxmodel::Field::Tag).map(|t| t.id.slot_in(&m)).ok_or("Gerät hat kein Kennzeichenfeld")?;
            s.set_object_text(page, idx, &tag);
            ctx.changed = true;
            Ok((json!({"ok": true}), format!("Kennzeichen {tag}")))
        }
        "delete_objects" => {
            ctx.ensure_proposal()?;
            let handles = handles_of(ctx.session.as_ref(), page, input)?;
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let before = s.doc(page).map(|d| d.objects.len()).unwrap_or(0);
            let all = s.expand_groups(page, &handles);
            let base_len = ctx.proposal.as_ref().map(|p| p.base_len).unwrap_or(0);
            let new_before = before.saturating_sub(base_len);
            let new_removed = all.iter().filter(|i| **i >= base_len).count();
            let s = ctx.session.as_mut().unwrap();
            s.delete_objects(page, &handles);
            let after = s.doc(page).map(|d| d.objects.len()).unwrap_or(0);
            // new objects stay at the end: keep the green highlight on them
            if let Some(p) = ctx.proposal.as_mut() {
                p.base_len = after.saturating_sub(new_before.saturating_sub(new_removed));
                p.removed += before.saturating_sub(after).saturating_sub(new_removed);
            }
            ctx.clear_selection = true;
            ctx.changed = true;
            let n = before.saturating_sub(after);
            Ok((json!({"removed_objects": n}), format!("{} gelöscht ({n} Objekte)", handles.len())))
        }
        "move_objects" => {
            ctx.ensure_proposal()?;
            let handles = handles_of(ctx.session.as_ref(), page, input)?;
            let (dx, dy) = (num(input, "dx")?, num(input, "dy")?);
            let grid = ctx.grid;
            let (dx, dy) = ((dx / grid).round() * grid, (dy / grid).round() * grid);
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let all = s.expand_groups(page, &handles);
            s.move_objects(page, &all, dx, dy);
            if let Some(p) = ctx.proposal.as_mut() {
                p.modified += handles.len();
            }
            ctx.changed = true;
            Ok((json!({"ok": true, "dx": dx, "dy": dy}), format!("{} verschoben ({dx}, {dy})", handles.len())))
        }
        "set_text" => {
            ctx.ensure_proposal()?;
            let h = input.get("handle").and_then(|h| h.as_u64()).ok_or("Parameter 'handle' fehlt")?;
            let text = text_of(input, "text")?;
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
            let handle = msformat::model::slot_of_handle(doc, h).ok_or_else(|| format!("Handle {h} gibt es auf Blatt {page} nicht"))?;
            let o = &doc.objects[handle];
            if o.is_locked() || o.text().is_none() {
                return Err("Das ist kein änderbarer Text (Formularteile sind gesperrt)".into());
            }
            s.set_object_text(page, handle, &text);
            if let Some(p) = ctx.proposal.as_mut() {
                p.modified += 1;
            }
            ctx.changed = true;
            Ok((json!({"ok": true}), format!("Text geändert: „{}“", text.replace('\n', " "))))
        }
        "add_page" => {
            let title = text_of(input, "title")?;
            ctx.ensure_proposal()?;
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            if s.project().is_none() {
                return Err("Blätter gibt es nur in einem Projekt (.ewf)".into());
            }
            // Vorbild ohne Angabe: das Blatt des Auftrags, wenn es ein Stromlaufblatt ist, sonst das nächste (nie das
            // Deckblatt oder ein Verzeichnis, nur weil der Nutzer gerade dort steht)
            let like = match input.get("like_page").and_then(|x| x.as_i64()) {
                Some(l) => l,
                None => crate::aufbau::model_sheet(s, page),
            };
            s.ensure_loaded(like).map_err(|_| format!("Blatt {like} gibt es nicht"))?;
            let list = s.page_list();
            let pages: HashSet<i64> = list.iter().map(|(n, _)| *n).collect();
            let num = match input.get("number").and_then(|x| x.as_i64()) {
                Some(n) if pages.contains(&n) => return Err(format!("Blatt {n} gibt es schon. Eine freie Nummer wählen oder 'number' weglassen.")),
                Some(n) => n,
                // zur Anlage im Titel (H12 … hinter H12, H13 … in den nächsten freien Zehnerblock), sonst nach dem Vorbild
                None => crate::aufbau::new_page_number(&list, &title, like).ok_or("Keine freie Blattnummer")?,
            };
            // same form as the model page: only its form parts (frame, title block)
            let mut doc = s.doc(like).ok_or("Blatt nicht gefunden")?.clone();
            doc.objects.retain(|o| o.is_locked());
            s.add_page_doc(num, doc, &title).map_err(|e| e.to_string())?;
            let base_len = s.doc(num).map(|d| d.objects.len()).unwrap_or(0);
            if let Some(p) = ctx.proposal.as_mut() {
                p.page = num;
                p.base_len = base_len;
            }
            ctx.page = num;
            ctx.switched_page = Some(num);
            ctx.changed = true;
            let h = ctx.session.as_ref().and_then(|s| s.doc(num)).map(|d| d.header()).ok_or("Blatt nicht gefunden")?;
            Ok((
                json!({"page": num, "title": title, "paper": h.paper.map(r1), "frame": h.frame.map(r1), "note": format!("Alle weiteren Zeichenwerkzeuge arbeiten auf Blatt {num}.")}),
                format!("Blatt {num} „{title}“ angelegt (Formular wie Blatt {like})"),
            ))
        }
        "list_plants" => {
            let s = ctx.session.as_ref().ok_or("Kein Dokument geöffnet")?;
            let v: Vec<Value> = msformat::session::pages::plants_of(&s.page_list()).into_iter().map(|(code, name, pages)| json!({"plant": code, "name": name, "pages": pages})).collect();
            let n = v.len();
            Ok((
                json!({"plants": v, "note": "Eine Anlage = alle Blätter, deren Titel mit ihrem Kürzel beginnt (Deckblatt und Stromlaufblätter). 'Wie H12' heisst: alle diese Blätter."}),
                format!("Anlagen gelesen ({n})"),
            ))
        }
        "copy_pages" => {
            ctx.ensure_proposal()?;
            let mut src: Vec<i64> = input.get("pages").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
            let plant = input.get("plant").and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
            let mut swaps: Vec<(String, String)> = input
                .get("replace")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|r| Some((r.get("from")?.as_str()?.trim().to_string(), r.get("to")?.as_str()?.trim().to_string()))).filter(|(a, _)| !a.is_empty()).collect())
                .unwrap_or_default();
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let list = s.page_list();
            if let Some(code) = &plant {
                src.extend(msformat::session::pages::plant_pages_of(&list, code));
                if let Some(to) = input.get("new_plant").and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()) {
                    swaps.insert(0, (code.trim_start_matches('=').to_string(), to.trim_start_matches('=').to_string()));
                }
            }
            if src.is_empty() {
                return Err("Keine Blätter: 'pages' oder 'plant' angeben.".into());
            }
            let have: Vec<i64> = list.iter().map(|p| p.0).collect();
            let map = msformat::session::pages::copy_targets(&have, &src, input.get("start").and_then(|v| v.as_i64()))?;
            let n = s.copy_pages(&map, &swaps).map_err(|e| e.to_string())?;
            let boxes: usize =
                map.iter().map(|(_, p)| s.doc(*p).map(|d| msformat::model::sheet(d).devices.iter().filter(|x| x.role == kxmodel::Role::Linked && x.class.is_reference()).count()).unwrap_or(0)).sum();
            let first = map[0].1;
            if let Some(p) = ctx.proposal.as_mut() {
                p.copied.extend(map.iter().copied());
                p.page = first;
                p.base_len = 0;
            }
            ctx.page = first;
            ctx.switched_page = Some(first);
            ctx.changed = true;
            let olds: Vec<i64> = map.iter().map(|m| m.0).collect();
            let news: Vec<i64> = map.iter().map(|m| m.1).collect();
            Ok((
                json!({"copied": map.iter().map(|(o, n)| json!({"from": o, "to": n})).collect::<Vec<_>>(), "texts_replaced": n, "plc_boxes_without_channel": boxes, "note": "Kennzeichen folgen den neuen Blattnummern, Netzschienen sind verknüpft. SPS-Boxen der Kopie haben noch keinen Kanal."}),
                format!("Blätter {} kopiert → {}", msformat::session::pages::compact_pages(&olds), msformat::session::pages::compact_pages(&news)),
            ))
        }
        "delete_pages" => {
            ctx.ensure_proposal()?;
            let mut list: Vec<i64> = input.get("pages").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
            list.sort();
            list.dedup();
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let have: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
            if list.is_empty() {
                return Err("Parameter 'pages' fehlt (Liste von Blattnummern).".into());
            }
            if let Some(n) = list.iter().find(|n| !have.contains(n)) {
                return Err(format!("Blatt {n} gibt es nicht."));
            }
            if list.len() >= have.len() {
                return Err("Das letzte Blatt bleibt: ein Schema braucht mindestens ein Blatt.".into());
            }
            for n in list.iter().rev() {
                s.remove_page(*n).map_err(|e| format!("Blatt {n}: {e}"))?;
            }
            let rest: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
            let at = rest.iter().copied().find(|n| *n > list[0]).or(rest.last().copied()).unwrap_or(1);
            if let Some(p) = ctx.proposal.as_mut() {
                if list.contains(&p.page) {
                    p.page = at;
                    p.base_len = s.doc(at).map(|d| d.objects.len()).unwrap_or(0);
                }
                p.removed += list.len();
            }
            if list.contains(&ctx.page) {
                ctx.page = at;
                ctx.switched_page = Some(at);
            }
            ctx.changed = true;
            Ok((json!({"deleted": list, "ok": true}), format!("Blätter gelöscht: {}", msformat::session::pages::compact_pages(&list))))
        }
        "add_link" => {
            ctx.ensure_proposal()?;
            let (x, y) = (num(input, "x")?, num(input, "y")?);
            let url = text_of(input, "url")?.trim().to_string();
            if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains(char::is_whitespace) {
                return Err("'url' muss eine vollständige Adresse mit https:// sein".into());
            }
            let label = input.get("label").and_then(|l| l.as_str()).map(str::trim).filter(|l| !l.is_empty());
            let size = input.get("size").and_then(|s| s.as_f64()).unwrap_or(8.0).clamp(4.0, 24.0);
            ctx.within_paper(x, y)?;
            let text = match label {
                Some(l) => format!("{l}\n{url}"),
                None => url.clone(),
            };
            // the whole text inside the drawing frame (width estimated from the longest line)
            let chars = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
            let right = x + chars * size * 0.55;
            let frame = ctx.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header().frame).ok_or("Blatt nicht gefunden")?;
            if right > frame[0] + frame[2] {
                return Err(format!(
                    "Der Link ist etwa {} breit und ragt bei x={x} über den Zeichenrahmen (rechts bis {}). Weiter links setzen (x ≤ {}) oder kleinere Schrift.",
                    r1(right - x),
                    r1(frame[0] + frame[2]),
                    r1((frame[0] + frame[2] - (right - x)).max(frame[0]))
                ));
            }
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let slot = s.add_text(page, [x, y], &text, size).ok_or("Text konnte nicht gesetzt werden")?;
            let handle = s.doc(page).and_then(|d| msformat::model::handle_at(d, slot));
            ctx.changed = true;
            Ok((json!({"handle": handle, "text": text}), format!("Link {}", label.unwrap_or(&url))))
        }
        "page_styles" => {
            let p = input.get("page").and_then(|x| x.as_i64()).unwrap_or(page);
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            s.ensure_loaded(p).map_err(|_| format!("Blatt {p} gibt es nicht"))?;
            let doc = s.doc(p).ok_or("Blatt nicht gefunden")?;
            Ok((style_summary(doc, p), format!("Stile von Blatt {p} gelesen")))
        }
        "match_style" => {
            ctx.ensure_proposal()?;
            // intern: mehrere Vorbilder ('like_pages'), dann gilt je Textart der häufigste Stil über alle
            let likes: Vec<i64> = input.get("like_pages").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
            let like = match likes.first() {
                Some(l) => *l,
                None => input.get("like_page").and_then(|x| x.as_i64()).ok_or("Parameter 'like_page' fehlt (das Blatt, das als Vorbild dient)")?,
            };
            let likes = if likes.is_empty() { vec![like] } else { likes };
            let mut targets: Vec<i64> = input.get("pages").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
            if targets.is_empty() {
                targets.push(page);
            }
            targets.sort();
            targets.dedup();
            targets.retain(|t| !likes.contains(t));
            if targets.is_empty() {
                return Err(format!("Vorbild und Ziel sind dasselbe Blatt {like}. Nenne mit 'pages' die Blätter, die wie Blatt {like} aussehen sollen."));
            }
            let what: Vec<String> = input.get("what").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_lowercase()).collect()).unwrap_or_default();
            let (texts, wires) = (what.is_empty() || what.iter().any(|w| w.starts_with("text")), what.is_empty() || what.iter().any(|w| w.starts_with("leitung")));
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            for l in &likes {
                s.ensure_loaded(*l).map_err(|_| format!("Blatt {l} gibt es nicht"))?;
            }
            for t in &targets {
                s.ensure_loaded(*t).map_err(|_| format!("Blatt {t} gibt es nicht"))?;
            }
            // das Vorbild ist ein Blatt: seine häufigsten Textstile je Textart, seine freien Texte und seine Strichstärke
            let like_doc = s.doc(like).ok_or("Blatt nicht gefunden")?;
            let has_wires = likes.iter().filter_map(|l| s.doc(*l)).any(|d| d.objects.iter().any(|o| !o.is_locked() && msformat::session::nets::is_wire(o)));
            let free_model = free_texts(like_doc);
            let base = crate::standard::Standard {
                check_texts: texts,
                check_wires: wires && has_wires,
                check_grid: false,
                check_terminals: false,
                check_bands: false,
                check_tags: false,
                check_symbols: false,
                ..Default::default()
            };
            let std = crate::standard::learn_pages(&base, s, Some(&likes));
            let mut model: Vec<String> = std
                .texts
                .iter()
                .filter_map(|t| t.size.map(|sz| format!("{} {} pt{}", crate::standard::text_kind_name(&t.kind), msformat::num::fmt_num(sz), if t.bold == Some(true) { " fett" } else { "" })))
                .collect();
            if !texts {
                model.clear();
            }
            // freie Texte (Titel eines Deckblatts, Beschriftungen): der Stil des Textes an derselben Stelle im Vorbild;
            // was kein Gegenstück hat, bekommt den Stil, den im Vorbild fast alle freien Texte haben (wenn es einen gibt)
            let usual_free = {
                let mut m: std::collections::BTreeMap<(i64, i32, String), usize> = std::collections::BTreeMap::new();
                for f in &free_model {
                    *m.entry(((f.1 * 100.0).round() as i64, f.2 & 1, f.3.clone())).or_default() += 1;
                }
                m.into_iter().max_by_key(|e| e.1).filter(|e| e.1 * 10 >= free_model.len() * 6).map(|e| (e.0 .0 as f64 / 100.0, e.0 .1, e.0 .2))
            };
            if texts {
                if let Some((sz, face, _)) = &usual_free {
                    model.push(format!("Freier Text {} pt{}", msformat::num::fmt_num(*sz), if face & 1 == 1 { " fett" } else { "" }));
                } else if !free_model.is_empty() {
                    model.push(format!("{} freie Texte in verschiedenen Grössen (gelten für Texte an derselben Stelle)", free_model.len()));
                }
            }
            if model.is_empty() && !(wires && has_wires) {
                return Err(format!("Blatt {like} hat nichts, von dem sich ein Stil ablesen lässt (keine Texte, keine Leitungen)."));
            }
            let mut fixes: Vec<crate::standard::StdFix> = Vec::new();
            let mut changed: Vec<Value> = Vec::new();
            for t in &targets {
                let (Some(doc), Some(m)) = (s.doc(*t), s.model(*t)) else { continue };
                for f in crate::standard::check_page(&std, *t, doc, &m, &|_| None, &|_| String::new()) {
                    if let Some(fix @ crate::standard::StdFix::Styles { .. }) = f.fix {
                        changed.push(json!({"page": t, "what": f.text, "objects": f.objs.len()}));
                        fixes.push(fix);
                    }
                }
                if texts && !free_model.is_empty() {
                    let mut changes: Vec<(usize, msformat::style::Attr, String)> = Vec::new();
                    let (mut n, mut left) = (0, 0);
                    for (i, pos, sz, face, font) in free_texts_at(doc) {
                        // Gegenstück: der nächste freie Text des Vorbilds, höchstens 60 pt entfernt
                        let twin = free_model
                            .iter()
                            .map(|m| (((m.0[0] - pos[0]).powi(2) + (m.0[1] - pos[1]).powi(2)).sqrt(), m))
                            .filter(|x| x.0 <= 60.0)
                            .min_by(|a, b| a.0.total_cmp(&b.0))
                            .map(|x| (x.1 .1, x.1 .2 & 1, x.1 .3.clone()));
                        let Some((wsz, wbold, wfont)) = twin.or_else(|| usual_free.clone()) else {
                            left += 1;
                            continue;
                        };
                        let before = changes.len();
                        if (sz - wsz).abs() > 0.01 {
                            changes.push((i, msformat::style::Attr::Tsize, msformat::num::fmt_num(wsz)));
                        }
                        if face & 1 != wbold {
                            changes.push((i, msformat::style::Attr::Tface, ((face & !1) | wbold).to_string()));
                        }
                        if !wfont.is_empty() && !font.eq_ignore_ascii_case(&wfont) {
                            changes.push((i, msformat::style::Attr::Tfont, wfont));
                        }
                        if changes.len() > before {
                            n += 1;
                        }
                    }
                    if n > 0 {
                        changed.push(json!({"page": t, "what": format!("Freie Texte: {n} an das Vorbild angeglichen"), "objects": n}));
                        fixes.push(crate::standard::StdFix::Styles { page: *t, changes });
                    }
                    if left > 0 {
                        changed.push(json!({"page": t, "what": format!("{left} freie Texte ohne Gegenstück im Vorbild bleiben, wie sie sind (set_style ändert sie einzeln)"), "objects": 0}));
                    }
                }
            }
            // nur Neues: was der Vorschlag auf seinem Blatt gezeichnet hat (Bestehendes behält sein Aussehen)
            if input.get("only_new").and_then(|v| v.as_bool()).unwrap_or(false) {
                if let Some((pp, from)) = ctx.proposal.as_ref().map(|p| (p.page, p.base_len)) {
                    for f in fixes.iter_mut() {
                        if let crate::standard::StdFix::Styles { page, changes } = f {
                            if *page == pp {
                                changes.retain(|c| c.0 >= from);
                            }
                        }
                    }
                    fixes.retain(|f| !matches!(f, crate::standard::StdFix::Styles { changes, .. } if changes.is_empty()));
                }
            }
            if fixes.is_empty() {
                let empty: Vec<i64> =
                    targets.iter().copied().filter(|t| s.doc(*t).is_some_and(|d| !d.objects.iter().any(|o| !o.is_locked() && o.text().is_some_and(|x| !x.trim().is_empty())))).collect();
                let note = if empty.is_empty() {
                    format!("Nichts zu ändern: Was sich von Blatt {like} ablesen lässt, ist auf den Zielblättern schon gleich.")
                } else {
                    format!("Nichts zu ändern: Blatt {} hat keine eigenen Texte (nur das Formular).", msformat::session::pages::compact_pages(&empty))
                };
                return Ok((json!({"applied": 0, "model": model, "left": changed, "note": note}), format!("Stil wie Blatt {like}: nichts zu ändern")));
            }
            let n = crate::standard::apply_fixes(s, &fixes, &crate::standard::follow_route, true).map_err(|e| e.to_string())?;
            if let Some(p) = ctx.proposal.as_mut() {
                p.modified += n;
            }
            ctx.changed = true;
            Ok((
                json!({"applied": n, "like_page": like, "pages": targets, "model": model, "changed": changed, "note": "model = was das Vorbild hat, changed = was auf welchem Blatt angeglichen wurde. Nenne dem Nutzer die Grössen."}),
                format!("Stil wie Blatt {like} auf {}: {n} Änderungen", msformat::session::pages::compact_pages(&targets)),
            ))
        }
        "set_style" => {
            ctx.ensure_proposal()?;
            let ids = ids_of(ctx.session.as_ref(), page, input)?;
            let size = input.get("size").and_then(|v| v.as_f64());
            let bold = input.get("bold").and_then(|v| v.as_bool());
            let font = input.get("font").and_then(|v| v.as_str()).map(str::trim).filter(|f| !f.is_empty()).map(String::from);
            let kind = input.get("kind").and_then(|v| v.as_str()).map(str::trim).filter(|k| !k.is_empty()).map(String::from);
            if size.is_none() && bold.is_none() && font.is_none() {
                return Err("Nichts zu ändern: 'size', 'bold' oder 'font' angeben.".into());
            }
            if size.is_some_and(|z| !(3.0..=96.0).contains(&z)) {
                return Err("'size' ist die Schriftgrösse in pt (3 bis 96).".into());
            }
            let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
            let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
            // Ziele: ein Text selbst, oder bei einem Gerät seine Texte (alle, oder nur die Art `kind`)
            let m = msformat::model::sheet(doc);
            let wanted = |field: &kxmodel::Field| kind.as_ref().is_none_or(|k| msformat::model::field_kind(field).eq_ignore_ascii_case(k));
            let mut ids_to: Vec<kxmodel::ElementId> = Vec::new();
            let add = |i: kxmodel::ElementId, to: &mut Vec<kxmodel::ElementId>| {
                if !to.contains(&i) {
                    to.push(i);
                }
            };
            for id in ids {
                match m.device_of(id) {
                    Some(d) => {
                        // ein Text des Geräts selbst (nicht ein Anschluss), ohne Textart: nur er; sonst die Texte des Geräts
                        let own = d.texts.iter().find(|t| t.id == id && t.field != kxmodel::Field::Pin && !t.text.trim().is_empty());
                        match own {
                            Some(t) if kind.is_none() => add(t.id, &mut ids_to),
                            _ => d.texts.iter().filter(|t| !t.text.trim().is_empty() && wanted(&t.field)).for_each(|t| add(t.id, &mut ids_to)),
                        }
                    }
                    // ein freier Text (eine Textart gilt nur für Gerätetexte)
                    None if kind.is_none() && m.texts.iter().any(|t| t.id == id && !t.text.trim().is_empty()) => add(id, &mut ids_to),
                    None => {}
                }
            }
            // die Schreibwege der Sitzung führen noch Plätze (E2.2)
            let targets: Vec<(usize, i32)> = ids_to.iter().map(|id| id.slot_in(&m)).map(|i| (i, doc.objects[i].style.tface())).collect();
            if targets.is_empty() {
                return Err("Unter diesen Handles ist kein Text. Texte der Geräte erreichst du über das Handle des Geräts (mit 'kind', z. B. 'sKen' für Kennzeichen).".into());
            }
            for (i, face) in &targets {
                if let Some(z) = size {
                    s.set_obj_style(page, *i, msformat::style::Attr::Tsize, &msformat::num::fmt_num(z));
                }
                if let Some(b) = bold {
                    s.set_obj_style(page, *i, msformat::style::Attr::Tface, &((face & !1) | b as i32).to_string());
                }
                if let Some(f) = &font {
                    s.set_obj_style(page, *i, msformat::style::Attr::Tfont, f);
                }
            }
            let n = targets.len();
            if let Some(p) = ctx.proposal.as_mut() {
                p.modified += n;
            }
            ctx.changed = true;
            Ok((json!({"changed_texts": n}), format!("Schrift geändert ({n} Texte)")))
        }
        other => Err(format!("Unbekanntes Werkzeug '{other}'")),
    }
}

/// Freie Texte eines Blatts (nicht gesperrt, nicht leer, nicht Teil eines Geräts): Handle, Ort, Grösse, Schnitt, Schriftart.
fn free_texts_at(doc: &msformat::doc::Doc) -> Vec<(usize, [f64; 2], f64, i32, String)> {
    let m = msformat::model::sheet(doc);
    m.texts.iter().filter(|t| !t.text.trim().is_empty()).map(|t| (t.id.slot_in(&m), t.at, t.size, doc.objects[t.id.slot_in(&m)].style.tface(), t.font.clone())).collect()
}

fn free_texts(doc: &msformat::doc::Doc) -> Vec<([f64; 2], f64, i32, String)> {
    free_texts_at(doc).into_iter().map(|t| (t.1, t.2, t.3, t.4)).collect()
}

/// Stile eines Blatts für `page_styles`: je Textart die übliche Schrift (Grösse, fett, Schriftart) und was davon
/// abweicht, dazu die Strichstärke der Leitungen. So sieht ein Agent, wie ein Blatt aussieht, ohne jedes Objekt zu lesen.
fn style_summary(doc: &msformat::doc::Doc, page: i64) -> Value {
    use std::collections::BTreeMap;
    let mut texts: BTreeMap<String, BTreeMap<(i64, bool, String), usize>> = BTreeMap::new();
    let mut wires: BTreeMap<i64, usize> = BTreeMap::new();
    let m = msformat::model::sheet(doc);
    let mut add = |key: String, size: f64, bold: bool, font: &str| *texts.entry(key).or_default().entry(((size * 100.0).round() as i64, bold, font.to_string())).or_default() += 1;
    for t in m.devices.iter().flat_map(|d| d.texts.iter()).filter(|t| !t.text.trim().is_empty()) {
        let code = msformat::model::field_kind(&t.field);
        if crate::standard::TEXT_KINDS.iter().any(|k| k.0 == code) {
            add(code, t.size, t.bold, &t.font);
        }
    }
    for t in m.texts.iter().filter(|t| !t.text.trim().is_empty()) {
        add("Text".into(), t.size, t.bold, &t.font);
    }
    for w in &m.wires {
        *wires.entry((w.width * 100.0).round() as i64).or_default() += 1;
    }
    let rows: Vec<Value> = texts
        .into_iter()
        .map(|(kind, m)| {
            let mut v: Vec<((i64, bool, String), usize)> = m.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1));
            let total: usize = v.iter().map(|x| x.1).sum();
            let show = |x: &((i64, bool, String), usize)| json!({"size": x.0 .0 as f64 / 100.0, "bold": x.0 .1, "font": x.0 .2, "count": x.1});
            json!({
                "kind": kind,
                "name": if kind == "Text" { "Freier Text" } else { crate::standard::text_kind_name(&kind) },
                "count": total,
                "usual": show(&v[0]),
                "others": v.iter().skip(1).take(4).map(show).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut w: Vec<(i64, usize)> = wires.into_iter().collect();
    w.sort_by(|a, b| b.1.cmp(&a.1));
    json!({
        "page": page,
        "texts": rows,
        "wire_width": w.first().map(|x| x.0 as f64 / 100.0),
        "other_wire_widths": w.iter().skip(1).take(3).map(|x| json!({"width": x.0 as f64 / 100.0, "count": x.1})).collect::<Vec<_>>(),
        "note": "usual = der häufigste Stil der Textart auf diesem Blatt. match_style überträgt die Stile der Gerätetexte und die Strichstärke auf andere Blätter, set_style ändert einzelne Texte.",
    })
}

fn within_paper(session: Option<&Session>, page: i64, x: f64, y: f64) -> Result<(), String> {
    let h = session.and_then(|s| s.doc(page)).map(|d| d.header()).ok_or("Blatt nicht gefunden")?;
    let p = h.paper;
    if x < p[0] || y < p[1] || x > p[0] + p[2] || y > p[1] + p[3] {
        return Err(format!("Punkt ({x}, {y}) liegt ausserhalb des Blatts (x {}..{}, y {}..{})", p[0], p[0] + p[2], p[1], p[1] + p[3]));
    }
    Ok(())
}

/// Elemente zu den Handles der KI (`handles: [..]`, feste Kennungen aus `get_page`); Formularteile abgelehnt.
fn ids_of(session: Option<&Session>, page: i64, input: &Value) -> Result<Vec<kxmodel::ElementId>, String> {
    let arr = input.get("handles").and_then(|h| h.as_array()).ok_or("Parameter 'handles' fehlt")?;
    let m = session.and_then(|s| s.model(page)).ok_or("Blatt nicht gefunden")?;
    let mut v = Vec::new();
    for h in arr {
        let h = h.as_u64().ok_or("Handles sind ganze Zahlen")?;
        let id = msformat::model::from_handle(h).filter(|id| m.has(*id)).ok_or_else(|| format!("Handle {h} gibt es auf Blatt {page} nicht (gelöscht oder von einem anderen Blatt)"))?;
        if m.is_form(id) {
            return Err(format!("Handle {h} ist ein gesperrtes Formularteil und darf nicht geändert werden"));
        }
        v.push(id);
    }
    if v.is_empty() {
        return Err("Keine Handles angegeben".into());
    }
    Ok(v)
}

/// Plätze der Objekte zu den Handles der KI (für die Schreibwege der Sitzung, die noch Plätze führen).
fn handles_of(session: Option<&Session>, page: i64, input: &Value) -> Result<Vec<usize>, String> {
    let ids = ids_of(session, page, input)?;
    let m = session.and_then(|s| s.model(page)).ok_or("Blatt nicht gefunden")?;
    Ok(ids.into_iter().map(|id| id.slot_in(&m)).collect())
}

#[cfg(test)]
#[path = "agent_tools_tests.rs"]
mod tests;
