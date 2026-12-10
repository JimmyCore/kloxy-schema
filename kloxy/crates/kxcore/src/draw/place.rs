//! Symbol setzen: der **Plan** des Werkzeugs. Bei jeder Bewegung rechnet der Kern, was ein Klick jetzt täte, und meldet es
//! (`InputOut::place_plan`): Einfügepunkt (mit Magnet auf Leitungen und Anschlüsse), die Leitungen, in die das Gerät
//! eingebunden wird, die Lücke dazwischen, Anschlüsse (verbunden oder offen), das nächste Kennzeichen und Hinweise. Der
//! Klick wendet **denselben** Plan an: Einfügepunkt wie gemeldet, Schnitt der Leitungen über `kxewf::session::plan_break_wires`,
//! dieselbe Regel, nach der `Session::place_symbol_ops` die Leitungen auftrennt.
//!
//! Drehen und Spiegeln (R, Umschalt+R) stehen im Werkzeug (`ToolState::place_rot`, `place_mirror`); das Schattenbild holt die
//! Oberfläche einmal je Stellung (`ipc symbol` mit Drehung), nicht je Bewegung. Alt: frei, ohne Fang und ohne Einbinden.
//!
//! Die Kosten je Bewegung bleiben klein: Anschlüsse des Symbols je Stellung einmal, Leitungen und Punkte aus dem Fang-Index.

use crate::base::geometry::snap_grid;
use crate::commands::CommandOut;
use crate::draw::snap::{SnapIndex, SnapKind};
use crate::draw::tools::{InputEv, InputOut, Tool};
use crate::out::{no, out};
use crate::workspace::Workspace;
use kxewf::draw::P;
use kxewf::library::SymbolFile;
use kxewf::session::{ops_of, plan_break_wires, transform_point, Transform};
use serde::Serialize;
use std::collections::HashSet;
use std::rc::Rc;

/// Genauigkeit, mit der ein Anschluss auf einem Leitungsende oder Punkt liegt (wie `wires::EPS`).
const SAME: f64 = 0.01;
/// So viele Anschlüsse des Symbols erzeugen höchstens Kandidaten für den Magnet.
const MAX_PINS: usize = 32;
/// So viele Verschiebungen prüft der Magnet höchstens.
const MAX_SHIFTS: usize = 48;

/// Ein Anschluss des Symbols im Plan.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct PlanPin {
    pub p: P,
    /// wird verbunden (Ende einer aufgetrennten Leitung, Leitungsende oder Anschluss an gleicher Stelle)
    pub connected: bool,
}

/// Was ein Klick mit dem Symbol-Werkzeug jetzt täte.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct PlacePlan {
    pub id: String,
    /// Drehung in Vierteln (0 bis 3) und Spiegelung: bestimmt das Schattenbild
    pub rot: u8,
    pub mirror: bool,
    /// Einfügepunkt (gefangen, mit Magnet)
    pub at: P,
    /// der Einfügepunkt wurde auf eine Leitung oder einen Anschluss gezogen
    pub magnet: bool,
    /// ein Klick trennt Leitungen auf (Einbinden)
    pub bind: bool,
    pub pins: Vec<PlanPin>,
    /// Leitungen, in die eingebunden wird (ganze Stücke, heute)
    pub wires: Vec<[f64; 4]>,
    /// Strecken, die der Klick aus diesen Leitungen herausnimmt
    pub gaps: Vec<[f64; 4]>,
    /// Kennzeichen, das das Gerät bekommt (leer: keines)
    pub tag: String,
    /// Hinweis am Zeiger
    pub hint: String,
    /// in der anderen Drehung würde das Gerät in eine Leitung passen
    pub turn: bool,
    /// Vorschläge, wohin sich die freien Anschlüsse verbinden liessen (gestrichelt; erst wenn der Zeiger ruht)
    pub auto: Vec<[f64; 4]>,
    /// Hilfslinien: gleiche Höhe oder Flucht wie ein Anschluss eines anderen Geräts, Mitte eines Pfads (siehe `draw::align`)
    #[serde(skip)]
    pub guides: Vec<[f64; 4]>,
    /// Leitungen, die der Klick nicht auftrennt (ein Abzweig läge sonst frei im Gerät)
    #[serde(skip)]
    pub keep: Vec<kxmodel::ElementId>,
}

/// Geometrie des Symbols in der gewählten Stellung (einmal je Symbol, Drehung und Spiegelung).
pub(crate) struct PlaceGeom {
    pub id: String,
    pub name: String,
    pub rot: u8,
    pub mirror: bool,
    pub sym: Rc<SymbolFile>,
    pub ops: Vec<Transform>,
    /// Anschlüsse relativ zum Einfügepunkt, in der Stellung
    pub pins: Vec<P>,
    /// dieselben, um ein weiteres Viertel gedreht (für den Hinweis „R: passend drehen“)
    pub pins_turn: Vec<P>,
    /// Rahmen des Symbols (x0, y0, x1, y1) relativ zum Einfügepunkt, in der Stellung
    pub frame: [f64; 4],
}

fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < SAME && (a[1] - b[1]).abs() < SAME
}

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

/// Ergebnis der Prüfung einer Lage: aufgetrennte Leitungen, Verbindung je Anschluss und die Zahl verbundener Anschlüsse.
struct Eval {
    splits: Vec<kxewf::session::WireSplit>,
    conn: Vec<bool>,
    score: usize,
    /// Leitungen, die nicht aufgetrennt werden, weil auf dem Stück zwischen den Anschlüssen ein Abzweig, Punkt oder Anschluss liegt
    /// (er hinge sonst frei im Gerät)
    keep: Vec<kxmodel::ElementId>,
}

/// Liegt auf dem Stück a–b (achsenparallel) im Inneren ein Kandidat des Fangindex (Leitungsende, Punkt, Anschluss)?
fn carries(ix: &SnapIndex, a: P, b: P) -> bool {
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let half = (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) / 2.0 + SAME;
    ix.within(mid, half).into_iter().any(|i| {
        let p = ix.pts[i as usize].p;
        if same(p, a) || same(p, b) {
            return false;
        }
        if (a[0] - b[0]).abs() < SAME {
            (p[0] - a[0]).abs() < SAME && p[1] > a[1].min(b[1]) + SAME && p[1] < a[1].max(b[1]) - SAME
        } else if (a[1] - b[1]).abs() < SAME {
            (p[1] - a[1]).abs() < SAME && p[0] > a[0].min(b[0]) + SAME && p[0] < a[0].max(b[0]) - SAME
        } else {
            false
        }
    })
}

/// Prüft die Lage `pins` (absolut): welche Leitungen trennt ein Klick auf (`bind`), welche Anschlüsse sind verbunden.
/// Gesperrte Leitungen (`locked`: Objektnummern) trennt kein Klick auf (die Sperre fiele sonst mit der Lage der Leitung weg).
fn eval(ix: &SnapIndex, pins: &[P], bind: bool, locked: &HashSet<kxmodel::ElementId>) -> Eval {
    let mut ids: Vec<u32> = Vec::new();
    for p in pins {
        ids.extend(ix.segs_near(*p, 0.02));
    }
    ids.sort_unstable();
    ids.dedup();
    ids.retain(|i| !locked.contains(&ix.seg_obj[*i as usize]));
    // `idx` der Auftrennung: Stück im Fangindex
    let mut splits = if bind { plan_break_wires(ids.iter().map(|i| (*i as usize, ix.segs[*i as usize])), pins) } else { vec![] };
    // ein Abzweig auf dem herausgeschnittenen Stück: diese Leitung bleibt ganz (der Klick bekommt sie als gesperrt mit)
    let keep: Vec<kxmodel::ElementId> = splits.iter().filter(|s| carries(ix, [s.first[2], s.first[3]], [s.second[0], s.second[1]])).map(|s| ix.seg_obj[s.idx]).collect();
    splits.retain(|s| !keep.contains(&ix.seg_obj[s.idx]));
    // ein Symbol mit einem einzigen Anschluss (Klemme) sitzt mitten auf der Leitung und ist damit verbunden; bei mehrpoligen gilt
    // nur das Einbinden oder ein Leitungsende (sonst zöge der Magnet ein quer stehendes Gerät mit einem Anschluss an die Leitung)
    let single = pins.len() == 1;
    let conn: Vec<bool> = pins
        .iter()
        .map(|p| {
            splits.iter().any(|s| same(*p, [s.first[2], s.first[3]]) || same(*p, [s.second[0], s.second[1]]))
                || ix.within(*p, 0.02).iter().any(|i| same(ix.pts[*i as usize].p, *p))
                || (single && ix.lines_at(*p) > 0)
        })
        .collect();
    let score = conn.iter().filter(|c| **c).count();
    Eval { splits, conn, score, keep }
}

/// Die beste Verschiebung des Einfügepunkts `c`: Kandidaten sind das Auflegen eines Anschlusses auf eine waagrechte oder
/// senkrechte Leitung (nur quer zur Leitung) und auf einen Anschluss oder ein Leitungsende in `reach`. Gewählt wird die Lage mit den
/// meisten verbundenen Anschlüssen, bei Gleichstand die kleinste Verschiebung (Verschiebung null gewinnt, wenn sie schon passt).
fn best_shift(ix: &SnapIndex, c: P, rel: &[P], reach: f64, bind: bool, locked: &HashSet<kxmodel::ElementId>) -> (P, Eval) {
    let mut shifts: Vec<P> = vec![[0.0, 0.0]];
    for r in rel.iter().take(MAX_PINS) {
        let p = add(c, *r);
        for i in ix.segs_near(p, reach) {
            let s = ix.segs[i as usize];
            if (s[0] - s[2]).abs() < SAME {
                let (lo, hi) = (s[1].min(s[3]), s[1].max(s[3]));
                let dx = s[0] - p[0];
                if dx.abs() <= reach && p[1] > lo + SAME && p[1] < hi - SAME {
                    shifts.push([dx, 0.0]);
                }
            } else if (s[1] - s[3]).abs() < SAME {
                let (lo, hi) = (s[0].min(s[2]), s[0].max(s[2]));
                let dy = s[1] - p[1];
                if dy.abs() <= reach && p[0] > lo + SAME && p[0] < hi - SAME {
                    shifts.push([0.0, dy]);
                }
            }
        }
        for i in ix.within(p, reach) {
            let q = ix.pts[i as usize].p;
            let d = [q[0] - p[0], q[1] - p[1]];
            if d[0].hypot(d[1]) <= reach {
                shifts.push(d);
            }
        }
        if shifts.len() >= MAX_SHIFTS {
            break;
        }
    }
    shifts.dedup_by(|a, b| same(*a, *b));
    let mut best: Option<(usize, f64, P, Eval)> = None;
    for d in shifts.into_iter().take(MAX_SHIFTS) {
        let at = add(c, d);
        let abs: Vec<P> = rel.iter().map(|r| add(at, *r)).collect();
        let e = eval(ix, &abs, bind, locked);
        let len = d[0].hypot(d[1]);
        let better = match &best {
            None => true,
            Some((s, l, _, _)) => e.score > *s || (e.score == *s && len + 1e-9 < *l),
        };
        if better {
            best = Some((e.score, len, d, e));
        }
    }
    let (_, _, d, e) = best.expect("die Verschiebung null ist immer dabei");
    (d, e)
}

impl Workspace {
    /// Symbol, Drehung und Anschlüsse für das Werkzeug bereit machen (einmal je Symbol und Stellung).
    pub(crate) fn ensure_place_geom(&mut self) -> Option<Rc<PlaceGeom>> {
        let id = self.tool.place.clone()?;
        let (rot, mirror) = (self.tool.place_rot, self.tool.place_mirror);
        if let Some(g) = &self.tool.place_geom {
            if g.id == id && g.rot == rot && g.mirror == mirror {
                return Some(g.clone());
            }
        }
        let info = self.doc.book.find(&id)?;
        let sym = self.doc.book.symbol(&info.path)?;
        let ops = ops_of(rot, mirror);
        let turned = |extra: Option<Transform>| -> Vec<P> {
            sym.pins()
                .into_iter()
                .map(|(_, p)| {
                    let mut q = p;
                    for op in ops.iter().copied().chain(extra) {
                        q = transform_point(op, [0.0, 0.0], q);
                    }
                    q
                })
                .collect()
        };
        // Rahmen = was das Gerät zeichnet (wie `device_frames` nach dem Setzen), nicht der Rahmen der Bibliothek: der ist grösser als
        // das Bild, und eine Verbindung von einem Anschluss am Rand nach aussen gälte sonst als „durch das Gerät“
        let mut frame = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for prim in kxewf::draw::symbol_prims_ops(&sym, [0.0, 0.0], &ops) {
            let b = kxsdk::geom::prim_bbox(&prim);
            if b.iter().all(|v| v.is_finite()) {
                frame = [frame[0].min(b[0]), frame[1].min(b[1]), frame[2].max(b[2]), frame[3].max(b[3])];
            }
        }
        if frame[0] > frame[2] {
            frame = [0.0; 4];
        }
        let g = Rc::new(PlaceGeom { id, name: info.name.clone(), rot, mirror, pins: turned(None), pins_turn: turned(Some(Transform::Rot90)), frame, ops, sym });
        self.tool.place_geom = Some(g.clone());
        Some(g)
    }

    /// Das Kennzeichen, das das Gerät bekäme (einmal je Blattstand und Symbol).
    fn place_tag_preview(&mut self, page: i64, g: &PlaceGeom) -> String {
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((p, n, id, t)) = &self.tool.place_tag {
            if *p == page && *n == gen && *id == g.id {
                return t.clone();
            }
        }
        let tag = self.doc.session.as_ref().and_then(|s| s.default_tag(page, &g.sym)).unwrap_or_default();
        self.tool.place_tag = Some((page, gen, g.id.clone(), tag.clone()));
        // das Blatt hat sich geändert (Setzen, Rückgängig, Löschen): Verbindungsvorschläge von vorher gelten nicht mehr
        self.tool.place_auto = None;
        tag
    }

    /// Der Plan für den Zeiger `raw` auf `page`: derselbe Weg für die Bewegung (Vorschau) und den Klick. `alt`: frei.
    /// Liefert zusätzlich Symbol und Schritte (Drehen, Spiegeln) zum Setzen.
    pub(crate) fn plan_place(&mut self, page: i64, raw: P, tol: f64, alt: bool) -> Option<(PlacePlan, Rc<PlaceGeom>)> {
        let g = self.ensure_place_geom()?;
        let ix = self.snap_index(page)?;
        let binds = self.doc.session.as_ref()?.place_binds(page, &g.sym);
        let (grid, zero) = self.doc.grid_of(page);
        let c = if alt || !self.tool.grid_snap { raw } else { snap_grid(raw, zero, grid) };
        let bind = binds && !alt;
        let reach = self.doc.snap_reach(tol);
        let locked = self.doc.locked_set(page);
        let (mut shift, mut ev) = if alt { ([0.0, 0.0], eval(&ix, &g.pins.iter().map(|r| add(c, *r)).collect::<Vec<_>>(), false, &locked)) } else { best_shift(&ix, c, &g.pins, reach, bind, &locked) };
        // Hilfslinien: gleiche Höhe wie andere Geräte, Pfadmitte. Ziehen dürfen sie nur, wenn kein Magnet auf eine Leitung oder einen
        // Anschluss gezogen hat (Einbinden geht vor)
        let guides = if alt {
            vec![]
        } else {
            // nur, wenn nichts verbunden ist: ein Anschluss auf einem Leitungsende oder fremden Anschluss bleibt dort
            let pull = shift == [0.0, 0.0] && ev.splits.is_empty() && ev.score == 0;
            let base = add(c, shift);
            let pins: Vec<P> = g.pins.iter().map(|r| add(base, *r)).collect();
            let f = g.frame;
            let al = self.align_guides(page, &pins, Some([base[0] + f[0], base[1] + f[1], base[0] + f[2], base[1] + f[3]]), &Default::default(), tol, pull, [raw[0] - base[0], raw[1] - base[1]]);
            if al.shift != [0.0, 0.0] {
                shift = add(shift, al.shift);
                ev = eval(&ix, &g.pins.iter().map(|r| add(add(c, shift), *r)).collect::<Vec<_>>(), bind, &locked);
            }
            al.guides
        };
        let at = add(c, shift);
        let abs: Vec<P> = g.pins.iter().map(|r| add(at, *r)).collect();
        // in der anderen Drehung würde es passen?
        let turn = bind && ev.score == 0 && !g.pins_turn.is_empty() && best_shift(&ix, c, &g.pins_turn, reach, true, &locked).1.score > 0;
        let tag = self.place_tag_preview(page, &g);
        let hint = if !ev.splits.is_empty() {
            let n = ev.splits.len();
            if n == 1 {
                "Klick bindet in die Leitung ein, Alt: nur ablegen".to_string()
            } else {
                format!("Klick bindet in {n} Leitungen ein, Alt: nur ablegen")
            }
        } else if !ev.keep.is_empty() {
            "Abzweig zwischen den Anschlüssen: hier nicht setzbar, Alt: nur ablegen".to_string()
        } else if turn {
            "R: passend drehen".to_string()
        } else {
            String::new()
        };
        // offene Vorschläge für das zuletzt gesetzte Gerät: der Zeiger sagt, wie man sie übernimmt
        let hint = if hint.is_empty() { self.auto_links().map(|(_, l)| format!("Enter: {} Verbindung(en) ziehen, Esc verwirft", l.len())).unwrap_or_default() } else { hint };
        // Verbindungsvorschläge der Vorschau gelten nur für genau diese Lage
        let auto = match &self.tool.place_auto {
            Some((p, l)) if same(*p, at) => l.clone(),
            _ => vec![],
        };
        let plan = PlacePlan {
            id: g.id.clone(),
            rot: g.rot,
            mirror: g.mirror,
            at,
            magnet: shift[0].abs() > 1e-9 || shift[1].abs() > 1e-9,
            bind: !ev.splits.is_empty(),
            pins: abs.iter().zip(&ev.conn).map(|(p, c)| PlanPin { p: *p, connected: *c }).collect(),
            wires: ev.splits.iter().map(|s| s.whole).collect(),
            gaps: ev.splits.iter().map(|s| [s.first[2], s.first[3], s.second[0], s.second[1]]).collect(),
            tag,
            hint,
            turn,
            auto,
            guides,
            keep: ev.keep.clone(),
        };
        Some((plan, g))
    }

    /// Verbindungsvorschläge für die freien Anschlüsse des schwebenden Symbols (nur wenn der Zeiger ruht): genau die Regel nach dem
    /// Klick (`Workspace::plan_links`), Vorschau == Klick. Der Netzgraph des Blatts ist je Stand zwischengespeichert.
    fn place_auto_links(&mut self, page: i64, plan: &PlacePlan, g: &PlaceGeom) -> Vec<[f64; 4]> {
        // dieselbe Regel wie nach dem Klick (`plan_links`): das schwebende Gerät zählt mit Anschlüssen und Rahmen als Gerät
        let sources: Vec<P> = plan.pins.iter().filter(|p| !p.connected).map(|p| p.p).collect();
        let all: Vec<P> = plan.pins.iter().map(|p| p.p).collect();
        let f = g.frame;
        let own = [plan.at[0] + f[0], plan.at[1] + f[1], plan.at[0] + f[2], plan.at[1] + f[3]];
        let inside = |p: P| p[0] >= own[0] - 0.5 && p[0] <= own[2] + 0.5 && p[1] >= own[1] - 0.5 && p[1] <= own[3] + 0.5;
        self.plan_links(page, &sources, &inside, Some((&all, own))).into_iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect()
    }

    pub(crate) fn input_place(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        match ev.kind.as_str() {
            // „up“ wie „move“: nach dem Klick bleiben Fangmarke und Plan stehen (sonst fiele das Schattenbild bis zur nächsten Bewegung zurück)
            // „double“ wie „move“: der zweite Klick eines Doppelklicks setzt nichts (siehe `place_last`), der Plan bleibt stehen
            "move" | "up" | "double" => match self.plan_place(ev.page, raw, ev.tol, ev.alt) {
                Some((mut plan, g)) => {
                    // der Zeiger ruht: Verbindungsvorschläge einmal rechnen
                    if self.tool.place_settled && !ev.alt && plan.auto.is_empty() {
                        let auto = self.place_auto_links(ev.page, &plan, &g);
                        self.tool.place_auto = Some((plan.at, auto.clone()));
                        plan.auto = auto;
                    }
                    self.tool.snap_kind.set(SnapKind::Insert);
                    out.snap = Some(plan.at);
                    out.guides = plan.guides.clone();
                    out.place_plan = Some(plan);
                }
                None => {
                    let (c, _) = self.snap_point(ev.page, raw, ev.tol);
                    out.snap = Some(c);
                }
            },
            "down" => {
                let Some(id) = self.tool.place.clone() else { return };
                let Some((plan, g)) = self.plan_place(ev.page, raw, ev.tol, ev.alt) else {
                    self.set_message("Symbol ist defekt.");
                    return;
                };
                out.snap = Some(plan.at);
                self.tool.snap_kind.set(SnapKind::Insert);
                // derselbe Ort wie das eben gesetzte Gerät, und seither nichts geändert (zweiter Klick eines Doppelklicks):
                // kein zweites Gerät deckungsgleich darauf
                if self.tool.place_last.as_ref().is_some_and(|(pg, at, gen, key)| *pg == ev.page && *gen == self.doc.gen && same(*at, plan.at) && *key == (g.id.clone(), g.rot, g.mirror)) {
                    self.set_message("Hier steht schon dasselbe Gerät (Doppelklick?): nichts gesetzt.");
                    out.guides = plan.guides.clone();
                    out.place_plan = Some(plan);
                    return;
                }
                // die Leitung trägt zwischen den Anschlüssen einen Abzweig: Einbinden ginge nicht, ohne ihn abzuschneiden, und
                // ohne Einbinden läge das Gerät kurzgeschlossen auf der Leitung. Nur mit Alt (frei ablegen).
                if !ev.alt && !plan.keep.is_empty() {
                    self.set_message("Nicht gesetzt: zwischen den Anschlüssen liegt ein Abzweig. Gerät verschieben oder mit Alt nur ablegen.");
                    out.guides = plan.guides.clone();
                    out.place_plan = Some(plan);
                    return;
                }
                // SPS-Symbole sind Geräte: auf einem Prinzipblatt wären sie nur Bild (kein Kennzeichen, kein Verweis, keine Karte)
                if kxsdk::library::plc::is_plc_symbol(&id) && self.doc.session.as_ref().is_some_and(|s| s.is_principle_sheet(ev.page)) {
                    self.set_message(format!(
                        "Nicht gesetzt: Blatt {} ist ein Prinzipschema. SPS-Karten und Kanal-Boxen gehören auf ein Elektroblatt (dort werden sie Geräte mit Kennzeichen und Verweis).",
                        ev.page
                    ));
                    out.guides = plan.guides.clone();
                    out.place_plan = Some(plan);
                    return;
                }
                self.tool.place_auto = None;
                let bind = !ev.alt;
                let locked = self.doc.locked_set(ev.page);
                self.doc.checkpoint();
                let s = self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                match s.place_symbol_ops(ev.page, &g.sym, plan.at, None, &g.ops, bind, &locked) {
                    Some(range) => {
                        // neues Gerät bekommt das nächste freie Kennzeichen, neue Klemmen die nächste Nummer
                        // a view of an existing device takes that device's tag
                        let tags = if self.tool.places_view() { 0 } else { s.retag_pasted(ev.page, &range) };
                        let terms = s.number_pasted_terminals(ev.page, &range);
                        // SPS-Kanal oder Kartenübersicht: Kennzeichen der Karte, Klemmennummern, Texte des Datenpunkts
                        let plc_note = match self.tool.plc_bind.take() {
                            Some(b) => Some(crate::plant::plc::apply_bind(self, ev.page, &range, &b)),
                            // Station oder Karte aus der Bibliothek: das Symbol ist das Gerät, die Daten folgen
                            None if kxsdk::library::plc::is_plc_symbol(&id) => crate::plant::plcdraw::adopt_placed(self),
                            None => None,
                        };
                        // «Gerät setzen aus Artikel»: Typ und Anschlussnamen des Artikels, im selben Schritt
                        let typ_note = self.tool.place_typ.clone().and_then(|(t, src)| self.doc.type_placed(ev.page, &range, &t, &src));
                        let typ_note = crate::commands::view_placed(self, ev.page, &range).or(typ_note);
                        self.select_ids(ev.page, range);
                        self.doc.touch(ev.page);
                        self.doc.book.remember(&id);
                        out.committed = Some(self.doc.gen);
                        self.propose_autoconnect(ev.page);
                        self.tool.place_last = Some((ev.page, plan.at, self.doc.gen, (g.id.clone(), g.rot, g.mirror)));
                        let bound = if plan.bind && bind { ", in die Leitung eingebunden" } else { "" };
                        match plc_note {
                            Some(note) => {
                                self.set_message(note);
                                // ein SPS-Symbol ist eine einzelne Darstellung: danach wieder Auswahl
                                self.tool.place = None;
                                self.tool.tool = Tool::Select;
                            }
                            None => self.set_message(format!(
                                "{} gesetzt{}{}{}{}",
                                g.name,
                                if tags > 0 { ", Kennzeichen vergeben" } else { "" },
                                if terms > 0 { ", Klemme nummeriert" } else { "" },
                                bound,
                                typ_note.map(|n| format!(". {n}")).unwrap_or_default()
                            )),
                        }
                        // der Plan für den nächsten Klick an derselben Stelle (Kennzeichen, Anschlüsse am neuen Gerät)
                        if let Some((mut next, _)) = self.plan_place(ev.page, raw, ev.tol, ev.alt) {
                            // Verbindungsvorschläge für das eben gesetzte Gerät: am Zeiger sagen, wie man sie übernimmt
                            if let Some((_, l)) = self.auto_links() {
                                next.hint = format!("Enter: {} Verbindung(en) ziehen, Esc verwirft", l.len());
                            }
                            out.snap = Some(next.at);
                            out.guides = next.guides.clone();
                            out.place_plan = Some(next);
                        }
                    }
                    None => {
                        self.doc.drop_checkpoint();
                        self.set_message("Symbol konnte nicht gesetzt werden.");
                    }
                }
            }
            "cancel" => {
                self.tool.cancel();
                self.tool.tool = Tool::Select;
                self.tool.place = None;
                self.tool.place_geom = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}

/// Befehl `tool.place.variant` (Tab) und `tool.place.variant.back` (Umschalt+Tab): das schwebende Symbol gegen die
/// nächste (vorige) Variante seiner Familie tauschen (`kxsdk::symbols::family`, Schütz -10 → -01 → -11). Drehung und
/// Spiegelung bleiben.
pub fn variant(w: &mut Workspace, back: bool) -> CommandOut {
    let Some(id) = w.tool.place.clone().filter(|_| w.tool.tool == Tool::Place) else {
        return no(w, "Erst ein Symbol wählen (Symbol, dann Tab wechselt die Variante).");
    };
    let vs = w.doc.book.variants(&id);
    let Some(at) = vs.iter().position(|v| v.id.eq_ignore_ascii_case(&id)).filter(|_| vs.len() > 1) else {
        return no(w, "Das Symbol hat keine Varianten.");
    };
    let n = vs.len();
    let k = if back { (at + n - 1) % n } else { (at + 1) % n };
    let title = w.doc.book.family(&vs[k].id).map(|m| m.title).unwrap_or_default();
    w.tool.place = Some(vs[k].id.clone());
    w.tool.place_geom = None;
    w.tool.place_auto = None;
    let msg = format!("{title} {} (Variante {} von {n}, Tab: nächste)", vs[k].label, k + 1);
    out(w, true, msg, vec![])
}

/// Befehl `tool.place.rotate` (R) und `tool.place.mirror` (Umschalt+R): das schwebende Symbol drehen (um 90°
/// im Sinne der Blattkoordinaten, wie „Drehen“) oder links/rechts spiegeln.
pub fn turn(w: &mut Workspace, mirror: bool) -> CommandOut {
    if w.tool.tool != Tool::Place || w.tool.place.is_none() {
        return no(w, "Erst ein Symbol wählen (Symbol, dann R dreht, Umschalt+R spiegelt).");
    }
    if mirror {
        // Spiegeln nach dem Drehen: dieselbe Stellung wie „erst spiegeln, dann Gegendrehung“
        w.tool.place_mirror = !w.tool.place_mirror;
        w.tool.place_rot = (4 - w.tool.place_rot) % 4;
    } else {
        w.tool.place_rot = (w.tool.place_rot + 1) % 4;
    }
    w.tool.place_geom = None;
    w.tool.place_auto = None;
    let msg = if mirror { "Symbol gespiegelt".to_string() } else { format!("Symbol gedreht ({}°)", 90 * w.tool.place_rot as u32) };
    out(w, true, msg, vec![])
}
