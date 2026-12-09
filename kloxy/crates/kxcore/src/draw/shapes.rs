//! Formen-Werkzeug: Rechteck, Rundeck, Oval, Bogen, Pfeillinie (zwei Klicks), Vieleck und Kurve (mehrere Klicks,
//! Doppelklick, Enter oder Rechtsklick beendet). Logik aus `msedit::sheet::ops::shape_tool`.
//! Die Vorschau kommt als Linienstücke in `InputOut::preview`.

use crate::draw::tools::{InputEv, InputOut, Tool};
use crate::workspace::Workspace;
use kxewf::draw::P;
use kxmodel::edit::{Edit, Figure, Fill, Stroke};
use kxsdk::wiring::linemode::curve_polyline;

pub const KINDS: &[(&str, &str)] = &[("Rect", "Rechteck"), ("RRect", "Rundeck"), ("Oval", "Oval"), ("Arc", "Bogen"), ("Poly", "Vieleck"), ("Curve", "Kurve"), ("Line_arr", "Pfeillinie")];

fn segs(pts: &[P], closed: bool) -> Vec<[f64; 4]> {
    let mut v: Vec<[f64; 4]> = pts.windows(2).map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]]).collect();
    if closed && pts.len() > 2 {
        let (a, b) = (pts[pts.len() - 1], pts[0]);
        v.push([a[0], a[1], b[0], b[1]]);
    }
    v
}

/// Pfeillinie: ohne Umschalt waagrecht oder senkrecht.
fn ortho(a: P, c: P) -> P {
    if (c[0] - a[0]).abs() >= (c[1] - a[1]).abs() {
        [c[0], a[1]]
    } else {
        [a[0], c[1]]
    }
}

/// Umriss der Zwei-Klick-Formen als Linienstücke (für die Vorschau).
pub fn outline(kind: &str, a: P, b: P) -> Vec<[f64; 4]> {
    let (x0, x1, y0, y1) = (a[0].min(b[0]), a[0].max(b[0]), a[1].min(b[1]), a[1].max(b[1]));
    match kind {
        "Line_arr" => vec![[a[0], a[1], b[0], b[1]]],
        "Oval" => {
            let (c, rx, ry) = ([(x0 + x1) / 2.0, (y0 + y1) / 2.0], (x1 - x0) / 2.0, (y1 - y0) / 2.0);
            let pts: Vec<P> = (0..=48)
                .map(|k| {
                    let t = k as f64 / 48.0 * std::f64::consts::TAU;
                    [c[0] + rx * t.cos(), c[1] + ry * t.sin()]
                })
                .collect();
            segs(&pts, false)
        }
        "Arc" => {
            // Viertelkreis von a nach b, Mittelpunkt in der Ecke (a.x, b.y)
            let (rx, ry) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
            let c = [a[0], b[1]];
            let (sy, sx) = ((a[1] - b[1]).signum(), (b[0] - a[0]).signum());
            let pts: Vec<P> = (0..=16)
                .map(|k| {
                    let f = k as f64 / 16.0 * std::f64::consts::FRAC_PI_2;
                    [c[0] + rx * sx * f.sin(), c[1] + ry * sy * f.cos()]
                })
                .collect();
            segs(&pts, false)
        }
        _ => segs(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true),
    }
}

impl Workspace {
    /// Formen-Werkzeug mit dieser Art einschalten (`Rect`, `RRect`, `Oval`, `Arc`, `Poly`, `Curve`, `Line_arr`).
    pub fn start_shape(&mut self, kind: &str) -> Result<String, String> {
        let Some((k, name)) = KINDS.iter().find(|(k, _)| k.eq_ignore_ascii_case(kind)) else { return Err(format!("Unbekannte Form „{kind}“.")) };
        self.tool.cancel();
        self.tool.tool = Tool::Shape;
        self.tool.shape = k;
        let how = if matches!(*k, "Poly" | "Curve") { "Punkte klicken, Doppelklick, Enter oder Rechtsklick beendet" } else { "ersten Punkt angeben" };
        Ok(format!("{} {how}", name.to_uppercase()))
    }

    fn shape_commit(&mut self, page: i64, kind: &str, pts: &[P], out: &mut InputOut) {
        let (a, b) = (pts.first().copied().unwrap_or_default(), pts.get(1).copied().unwrap_or_default());
        let figure = match kind {
            "Rect" => Figure::Rect { a, b },
            "RRect" => Figure::RoundRect { a, b },
            "Oval" => Figure::Oval { a, b },
            "Arc" => Figure::Arc { from: a, to: b },
            "Line_arr" => Figure::Arrow { from: a, to: b },
            _ => Figure::Polygon(pts.to_vec()),
        };
        if pts.len() < 2 {
            self.set_message("Die Form konnte nicht gesetzt werden.");
            return;
        }
        self.doc.checkpoint();
        let s = self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
        match kxsdk::ops::apply(s, page, |sheet| Edit::AddShape { sheet, figure, stroke: Stroke::default(), fill: Fill::None }).ok().and_then(|r| r.new.first().copied()) {
            Some(i) => {
                self.select_ids(page, [i]);
                self.doc.touch(page);
                out.committed = Some(self.doc.gen);
            }
            None => {
                self.doc.drop_checkpoint();
                self.set_message("Die Form konnte nicht gesetzt werden.");
            }
        }
    }

    fn finish_poly(&mut self, out: &mut InputOut) {
        let curve = self.tool.shape == "Curve";
        let pts = std::mem::take(&mut self.tool.poly);
        let Some((page, _)) = self.tool.shape_start.take() else { return };
        if pts.len() < 2 {
            self.set_message("Ein Vieleck braucht mindestens zwei Punkte.");
            return;
        }
        // eine Kurve wird als dichte Punktfolge gespeichert (ein gewöhnliches Vieleck)
        let pts = if curve { curve_polyline(&pts) } else { pts };
        self.shape_commit(page, "Poly", &pts, out);
        self.set_message("Form gesetzt.");
    }

    pub(crate) fn input_shape(&mut self, ev: &InputEv, out: &mut InputOut) {
        let kind = self.tool.shape;
        let from = self.tool.shape_start.filter(|s| s.0 == ev.page).map(|s| if matches!(kind, "Poly" | "Curve") { self.tool.poly.last().copied().unwrap_or(s.1) } else { s.1 });
        let (c, _, tr) = self.snap_track(ev.page, [ev.x, ev.y], ev.tol, from);
        if ev.kind == "move" {
            out.tracks = tr;
        }
        let poly = matches!(kind, "Poly" | "Curve");
        match ev.kind.as_str() {
            "move" => {
                out.snap = Some(c);
                if poly {
                    if let Some((page, _)) = self.tool.shape_start {
                        if page == ev.page {
                            let mut pg = self.tool.poly.clone();
                            pg.push(c);
                            let shown = if kind == "Curve" { curve_polyline(&pg) } else { pg };
                            out.preview = segs(&shown, false);
                        }
                    }
                } else if let Some((page, a)) = self.tool.shape_start {
                    if page == ev.page {
                        let b = if kind == "Line_arr" && !ev.shift { ortho(a, c) } else { c };
                        out.preview = outline(kind, a, b);
                    }
                }
            }
            "down" => {
                out.snap = Some(c);
                if poly {
                    if self.tool.shape_start.map(|s| s.0 != ev.page).unwrap_or(false) {
                        return;
                    }
                    self.tool.shape_start = Some((ev.page, c));
                    // Klick auf den Startpunkt schliesst das Vieleck
                    if kind == "Poly" && self.tool.poly.len() >= 2 && self.tool.poly[0] == c {
                        self.tool.poly.push(c);
                        self.finish_poly(out);
                    } else if self.tool.poly.last() != Some(&c) {
                        self.tool.poly.push(c);
                    }
                } else {
                    match self.tool.shape_start {
                        None => {
                            self.tool.shape_start = Some((ev.page, c));
                            self.set_message("Zweiten Punkt angeben (Esc bricht ab)");
                        }
                        Some((page, a)) if page == ev.page => {
                            let b = if kind == "Line_arr" && !ev.shift { ortho(a, c) } else { c };
                            if a != b {
                                self.shape_commit(page, kind, &[a, b], out);
                            }
                            self.tool.shape_start = None;
                            out.preview.clear();
                        }
                        Some(_) => {}
                    }
                }
            }
            "double" | "finish" => {
                if poly {
                    self.finish_poly(out);
                } else if ev.kind == "finish" {
                    self.tool.shape_start = None;
                }
            }
            "cancel" => {
                self.tool.shape_start = None;
                self.tool.poly.clear();
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}
