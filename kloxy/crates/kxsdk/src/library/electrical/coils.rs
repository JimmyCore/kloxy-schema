//! Contactor and relay coils with their contact mirror.

use super::draw::{feld, pin_r, spec, DASH};
use crate::library::sketch::{slot, Sketch, WHITE};
use kxmodel::symbol::{Filling, Slot, SymbolDefinition};
use kxmodel::{Field, Role};

/// A place in the contact mirror: the contact kind of the slot (`L1_0`, `NC_0`, `NO_0`, `NS_0`) and contact numbers.
#[derive(Clone)]
pub(super) struct Platz(pub(super) &'static str, pub(super) &'static [&'static str]);

/// Top edge of the contact mirror below the coil (as in EWF: at the bottom of the current path).
const SPIEGEL_Y: f64 = -135.0;

/// Contact mirror: per place a small switching element (horizontal), the numbers left and right, the reference text of
/// the slot to the left; a dashed line links the moving contacts. Returns the slots and the bottom edge.
fn spiegel(s: &mut Sketch, plaetze: &[Platz]) -> (Vec<Slot>, f64) {
    let mut slots = Vec::new();
    let mut y = SPIEGEL_Y;
    let top = y + 4.0;
    for Platz(art, nr) in plaetze {
        let typ = art.split('_').next().unwrap_or(art);
        if typ == "NS" {
            // changeover: common pin on the right, break contact top left, make contact bottom left
            let (yo, yu, ym) = (y, y - 12.0, y - 6.0);
            s.line([-16.0, yo], [-8.0, yo]).line([-16.0, yu], [-8.0, yu]).line([16.0, ym], [8.0, ym]).line([8.0, ym], [-7.0, yo + 1.0]);
            slots.push(slot(
                art,
                [-65.0, yu - 3.0, 45.0, 15.0],
                15.0,
                vec![([6.0, ym - 1.0, 10.0, 9.0], 9.0, nr[0]), ([-18.0, yo, 10.0, 9.0], 9.0, nr[1]), ([-18.0, yu - 9.0, 10.0, 9.0], 9.0, nr[2])],
            ));
            y -= 32.0;
        } else {
            s.line([-16.0, y], [-8.0, y]).line([16.0, y], [8.0, y]);
            if typ == "NO" {
                s.line([-8.0, y], [-8.0, y - 4.0]).line([8.0, y], [-10.0, y - 3.0]);
            } else {
                s.line([8.0, y], [-7.0, y + 5.0]);
            }
            slots.push(slot(art, [-65.0, y - 8.0, 45.0, 15.0], 15.0, vec![([-18.0, y, 10.0, 9.0], 9.0, nr[0]), ([6.0, y, 10.0, 9.0], 9.0, nr[1])]));
            y -= 15.0;
        }
    }
    let bottom = y + 15.0 - 6.0;
    s.dashed(&DASH).line([0.0, top], [0.0, bottom + 4.0]).solid();
    (slots, bottom)
}

/// Contactor or relay coil A1/A2 with contact mirror.
pub(super) fn spule(id: &str, name: &str, typ: &str, plaetze: &[Platz]) -> SymbolDefinition {
    let mut s = Sketch::new();
    s.line([0.0, 0.0], [0.0, -13.0]).line([0.0, -28.0], [0.0, -40.0]);
    s.fill(WHITE).rect(-15.0, -28.0, 30.0, 15.0).fill(Filling::Clear);
    let (slots, bottom) = spiegel(&mut s, plaetze);
    let fields = vec![feld(Field::Tag, [-72.0, -32.0, 52.0, 18.0], 18.0, 2), feld(Field::Type, [-65.0, -52.0, 60.0, 12.0], 12.0, 2)];
    let mut sym = spec(id, name, Role::Main, "Kon_K", typ, s, fields, vec![pin_r("A1", 0.0, 0.0, -12.0), pin_r("A2", 0.0, -40.0, -3.0)], [-18.0, bottom, 36.0, -bottom]);
    sym.slots = slots;
    crate::library::sketch::finish(sym)
}

pub(super) const HAUPT: [Platz; 3] = [Platz("L1_0", &["1", "2"]), Platz("L2_0", &["3", "4"]), Platz("L3_0", &["5", "6"])];
