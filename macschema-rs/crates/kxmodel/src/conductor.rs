//! Leiter und Netze eines Blatts (Regel M4, `docs/kloxy-engine-plan.md`): Ein Leiter ist ein Zug von Leitungsstücken
//! zwischen zwei Enden; was an einem Ende hängt, ist Wissen im Modell, kein Abstand zwischen Punkten. Bei EWF liest der
//! Adapter die Enden aus der Geometrie (dieselben Regeln wie die Netze bisher), ein eigenes Format speichert sie.

use crate::{ElementId, P};

/// Woran ein Ende eines Leiters hängt (oder ein Punkt mitten auf ihm, `Conductor::taps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    /// Anschluss eines Geräts (Kennung des Anschlusstexts; bei einer Klemme auch ihre zweite Seite)
    Pin(ElementId),
    /// Verbindungspunkt
    Junction(ElementId),
    /// Durchgangspunkt eines Symbols: Die Leitung ist am Symbol (oder seiner Beschriftung) unterbrochen und läuft beim
    /// Gegenpunkt `to` weiter (keiner: das Symbol hat keinen Gegenpunkt auf der Achse)
    Through { port: ElementId, to: Option<ElementId> },
    /// Stoss: hier enden mehrere Leiter ohne Verbindungspunkt (verbunden, wie die Enden zweier Leitungen)
    Joint,
    /// liegt mitten auf einem anderen Leiter ohne Verbindungspunkt: nicht verbunden
    OnWire(ElementId),
    /// frei: hier hängt nichts
    Free,
}

/// Ein Leiter: Leitungsstücke, die an glatten Knicken aneinanderstossen (genau zwei Enden, nichts sonst dort).
#[derive(Clone, Debug, PartialEq)]
pub struct Conductor {
    /// Kennung des ersten Stücks (der Leiter hat in EWF keine eigene)
    pub id: ElementId,
    /// die Stücke, vom Ende `a` zum Ende `b`
    pub wires: Vec<ElementId>,
    /// Verlauf von `a` nach `b` (Knickpunkte)
    pub path: Vec<P>,
    pub a: End,
    pub b: End,
    /// was mitten auf dem Leiter anschliesst (Anschluss oder Verbindungspunkt auf einem Stück)
    pub taps: Vec<End>,
    /// Platz des Netzes in `Sheet::nets`
    pub net: usize,
}

impl Conductor {
    /// Beide Enden.
    pub fn ends(&self) -> [End; 2] {
        [self.a, self.b]
    }

    /// Anfangs- und Endpunkt.
    pub fn end_points(&self) -> Option<(P, P)> {
        Some((*self.path.first()?, *self.path.last()?))
    }

    /// Hängt der Leiter (an einem Ende oder mitten drauf) an `x`?
    pub fn touches(&self, x: End) -> bool {
        self.a == x || self.b == x || self.taps.contains(&x)
    }
}

/// Ein Netz eines Blatts: was leitend zusammenhängt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    /// Plätze in `Sheet::conductors`
    pub conductors: Vec<usize>,
    pub wires: Vec<ElementId>,
    pub junctions: Vec<ElementId>,
    /// Anschlüsse von Geräten (Kennung des Anschlusstexts)
    pub pins: Vec<ElementId>,
}
