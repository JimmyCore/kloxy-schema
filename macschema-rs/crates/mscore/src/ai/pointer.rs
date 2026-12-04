//! Agenten-Zeiger (aus `swarm.rs` von msedit, ohne Oberfläche): wo ein Agent mit seinem letzten Werkzeugaufruf gearbeitet hat.
//!
//! Der Kern führt Werkzeuge sofort aus. Er merkt sich je Sitzung die letzten Orte (Blatt, Rahmen, Punkt, Leitungsweg) und
//! liefert sie im Zustandsbild; die Oberfläche lässt den Zeiger der Reihe nach dorthin gleiten und zeichnet Rahmen und Namen.
//! Lesende Werkzeuge haben keinen Ort und bewegen den Zeiger nicht.

use serde::Serialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::time::Instant;

type P = [f64; 2];

/// So viele Schritte hält die Sitzung vor (genug für eine Antwort mit vielen Werkzeugaufrufen).
pub const KEEP: usize = 12;

/// Wie lange ein Zeiger nach dem Ende der Arbeit noch im Zustandsbild steht (die Oberfläche blendet ihn aus).
pub const LINGER_SECS: u64 = 6;

/// Farben der Zeiger, nach Agent (die Oberfläche kennt dieselben sechs).
pub const COLORS: usize = 6;

/// Ort eines Werkzeugaufrufs auf dem Blatt.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Step {
    /// laufende Nummer in der Sitzung (die Oberfläche spielt nur neue ab)
    pub seq: u64,
    pub page: i64,
    /// Rahmen des Betroffenen [x0, y0, x1, y1] in Blattkoordinaten (y nach oben)
    pub rect: [f64; 4],
    /// Punkt, an dem der Zeiger klickt
    pub point: P,
    /// Weg einer Leitung (leer bei allen anderen Werkzeugen)
    pub path: Vec<P>,
    pub tool: String,
}

/// Die letzten Orte einer Sitzung.
#[derive(Clone, Debug, Default)]
pub struct Pointer {
    pub seq: u64,
    pub steps: VecDeque<Step>,
    /// Zeit des letzten Schritts
    pub at: Option<Instant>,
}

impl Pointer {
    pub fn push(&mut self, page: i64, t: Target, tool: &str) {
        self.seq += 1;
        self.steps.push_back(Step { seq: self.seq, page, rect: t.rect, point: t.point, path: t.path, tool: tool.to_string() });
        while self.steps.len() > KEEP {
            self.steps.pop_front();
        }
        self.at = Some(Instant::now());
    }

    /// Steht der Zeiger noch im Zustandsbild? Solange die Sitzung arbeitet, oder kurz danach.
    pub fn shown(&self, working: bool) -> bool {
        !self.steps.is_empty() && (working || self.at.map(|t| t.elapsed().as_secs() < LINGER_SECS).unwrap_or(false))
    }
}

/// Der Zeiger eines Agenten im Zustandsbild.
#[derive(Clone, Debug, Serialize)]
pub struct PointerInfo {
    pub session: u64,
    pub agent: u64,
    pub name: String,
    /// Farbnummer 0..5
    pub color: usize,
    /// die Sitzung arbeitet noch (sonst blendet die Oberfläche den Zeiger aus)
    pub active: bool,
    /// das Modell denkt gerade über den nächsten Schritt nach
    pub thinking: bool,
    pub steps: Vec<Step>,
}

/// Wohin ein Werkzeug wirkt.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub point: P,
    pub rect: [f64; 4],
    pub path: Vec<P>,
}

fn num(input: &Value, k: &str) -> Option<f64> {
    input.get(k).and_then(|v| v.as_f64())
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn centre(r: [f64; 4]) -> P {
    [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]
}

fn handles_of(input: &Value) -> Vec<usize> {
    let mut v: Vec<usize> = Vec::new();
    if let Some(h) = input.get("handle").and_then(|h| h.as_u64()) {
        v.push(h as usize);
    }
    if let Some(a) = input.get("handles").and_then(|a| a.as_array()) {
        v.extend(a.iter().filter_map(|h| h.as_u64()).map(|h| h as usize));
    }
    v
}

/// Ort eines Werkzeugaufrufs, vor der Ausführung berechnet (ein gelöschtes Objekt hat danach keinen Rahmen mehr).
/// `bbox_of` liefert den Rahmen eines Objekts des Blatts. `None` für lesende Werkzeuge und Fehleingaben.
pub fn target(bbox_of: impl Fn(usize) -> Option<[f64; 4]>, name: &str, input: &Value) -> Option<Target> {
    match name {
        "draw_wire" => {
            let pts: Vec<P> = input.get("points")?.as_array()?.iter().filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?])).collect();
            if pts.len() < 2 {
                return None;
            }
            let rect = pts.iter().fold([pts[0][0], pts[0][1], pts[0][0], pts[0][1]], |r, p| union(r, [p[0], p[1], p[0], p[1]]));
            Some(Target { point: pts[0], rect, path: pts })
        }
        "add_junction" => {
            let (x, y) = (num(input, "x")?, num(input, "y")?);
            Some(Target { point: [x, y], rect: [x - 4.0, y - 4.0, x + 4.0, y + 4.0], path: vec![] })
        }
        "add_text" | "add_link" => {
            let (x, y) = (num(input, "x")?, num(input, "y")?);
            Some(Target { point: [x, y], rect: [x - 4.0, y - 4.0, x + 60.0, y + 12.0], path: vec![] })
        }
        "place_symbol" => {
            let (x, y) = (num(input, "x")?, num(input, "y")?);
            Some(Target { point: [x, y], rect: [x - 20.0, y - 20.0, x + 20.0, y + 20.0], path: vec![] })
        }
        "place_field_feeder" => {
            let (x, y) = (num(input, "x")?, num(input, "y")?);
            Some(Target { point: [x, y], rect: [x - 40.0, y - 70.0, x + 40.0, y + 10.0], path: vec![] })
        }
        "set_device_tag" | "set_text" | "delete_objects" | "move_objects" => {
            let rect = handles_of(input).into_iter().take(60).filter_map(&bbox_of).reduce(union)?;
            Some(Target { point: centre(rect), rect, path: vec![] })
        }
        _ => None,
    }
}

/// Nach der Ausführung: der genaue Rahmen aus dem Ergebnis (`place_symbol`), bei `move_objects` um die Verschiebung versetzt.
pub fn refine(t: &mut Target, name: &str, result: &Value) {
    let bbox = result.get("bbox").and_then(|b| b.as_array()).and_then(|b| Some([b.first()?.as_f64()?, b.get(1)?.as_f64()?, b.get(2)?.as_f64()?, b.get(3)?.as_f64()?]));
    if let Some(b) = bbox {
        t.rect = b;
    }
    if name == "move_objects" {
        let (dx, dy) = (num(result, "dx").unwrap_or(0.0), num(result, "dy").unwrap_or(0.0));
        t.rect = [t.rect[0] + dx, t.rect[1] + dy, t.rect[2] + dx, t.rect[3] + dy];
        t.point = centre(t.rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reading_tools_have_no_place() {
        assert!(target(|_| None, "get_page", &json!({})).is_none());
        assert!(target(|_| None, "check_standard", &json!({"page": 3})).is_none());
        assert!(target(|_| None, "place_symbol", &json!({"symbol_id": "X"})).is_none(), "ohne Ort kein Zeiger");
    }

    #[test]
    fn wire_has_its_path_and_a_frame() {
        let t = target(|_| None, "draw_wire", &json!({"points": [[10, 20], [10, 60], [50, 60]]})).unwrap();
        assert_eq!(t.point, [10.0, 20.0]);
        assert_eq!(t.rect, [10.0, 20.0, 50.0, 60.0]);
        assert_eq!(t.path.len(), 3);
    }

    #[test]
    fn handles_give_the_union_and_move_shifts_it() {
        let boxes = [[0.0, 0.0, 10.0, 10.0], [20.0, 20.0, 30.0, 40.0]];
        let mut t = target(|h| boxes.get(h).copied(), "move_objects", &json!({"handles": [0, 1], "dx": 5, "dy": 0})).unwrap();
        assert_eq!(t.rect, [0.0, 0.0, 30.0, 40.0]);
        refine(&mut t, "move_objects", &json!({"ok": true, "dx": 10.0, "dy": -10.0}));
        assert_eq!(t.rect, [10.0, -10.0, 40.0, 30.0]);
        assert_eq!(t.point, [25.0, 10.0]);
    }

    #[test]
    fn steps_are_numbered_and_limited() {
        let mut p = Pointer::default();
        for i in 0..(KEEP + 5) {
            p.push(1, Target { point: [i as f64, 0.0], rect: [0.0; 4], path: vec![] }, "add_junction");
        }
        assert_eq!(p.steps.len(), KEEP);
        assert_eq!(p.steps.back().unwrap().seq, (KEEP + 5) as u64);
        assert!(p.shown(true));
    }
}
