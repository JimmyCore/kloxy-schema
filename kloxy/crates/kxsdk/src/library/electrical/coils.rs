//! Contactor and relay coils with their contact mirror.

use super::draw::{feld, line, pin_r, rect, spec, DURCH, LEER, STRICH, WEISS};
use kxewf::raw::{Line, Record};
use kxewf::symwrite::SymbolSpec;
use kxmodel::num::key_nums;

/// A place in the contact mirror: EWF kind (`L1_0`, `NC_0`, `NO_0`, `NS_0`) and contact numbers.
#[derive(Clone)]
pub(super) struct Platz(pub(super) &'static str, pub(super) &'static [&'static str]);

/// Top edge of the contact mirror below the coil (as in EWF: at the bottom of the current path).
const SPIEGEL_Y: f64 = -135.0;

fn text_obj(head: &str, kind: &str, r: [f64; 4], size: f64, text: Option<&str>) -> Record {
    let mut o = Record::new(format!("Obj {head}"));
    o.lines.push(Line::new("tfont ArialNarrow"));
    o.lines.push(Line::new(format!("tsize {}", kxmodel::num::fmt_num(size))));
    o.lines.push(Line::new("tjust 0"));
    o.lines.push(Line::new(format!("kind {kind}")));
    o.lines.push(Line::new(key_nums("rect", &r)));
    if let Some(t) = text {
        o.lines.push(Line::with_payload("text", t.as_bytes().to_vec()));
    }
    o
}

/// Contact mirror: per place a small switching element (horizontal), the numbers left and right, the reference text
/// (`sQue`) to the left; a dashed line links the moving contacts. Returns drawing, objects and the
/// bottom edge.
fn spiegel(plaetze: &[Platz]) -> (Vec<String>, Vec<Record>, f64) {
    let (mut s, mut o) = (Vec::new(), Vec::new());
    let mut y = SPIEGEL_Y;
    let top = y + 4.0;
    for Platz(art, nr) in plaetze {
        let typ = art.split('_').next().unwrap_or(art);
        if typ == "NS" {
            // changeover: common pin on the right, break contact top left, make contact bottom left
            let (yo, yu, ym) = (y, y - 12.0, y - 6.0);
            s.extend([line([-16.0, yo], [-8.0, yo]), line([-16.0, yu], [-8.0, yu]), line([16.0, ym], [8.0, ym]), line([8.0, ym], [-7.0, yo + 1.0])]);
            o.push(text_obj("sQue", art, [-65.0, yu - 3.0, 45.0, 15.0], 15.0, None));
            o.push(text_obj("qPin", "0", [6.0, ym - 1.0, 10.0, 9.0], 9.0, Some(nr[0])));
            o.push(text_obj("qPin", "1", [-18.0, yo, 10.0, 9.0], 9.0, Some(nr[1])));
            o.push(text_obj("qPin", "2", [-18.0, yu - 9.0, 10.0, 9.0], 9.0, Some(nr[2])));
            y -= 32.0;
        } else {
            s.extend([line([-16.0, y], [-8.0, y]), line([16.0, y], [8.0, y])]);
            if typ == "NO" {
                s.extend([line([-8.0, y], [-8.0, y - 4.0]), line([8.0, y], [-10.0, y - 3.0])]);
            } else {
                s.push(line([8.0, y], [-7.0, y + 5.0]));
            }
            o.push(text_obj("sQue", art, [-65.0, y - 8.0, 45.0, 15.0], 15.0, None));
            o.push(text_obj("qPin", "0", [-18.0, y, 10.0, 9.0], 9.0, Some(nr[0])));
            o.push(text_obj("qPin", "1", [6.0, y, 10.0, 9.0], 9.0, Some(nr[1])));
            y -= 15.0;
        }
    }
    let bottom = y + 15.0 - 6.0;
    s.extend([STRICH.into(), line([0.0, top], [0.0, bottom + 4.0]), DURCH.into()]);
    (s, o, bottom)
}

/// Contactor or relay coil A1/A2 with contact mirror.
pub(super) fn spule(id: &str, name: &str, typ: &str, plaetze: &[Platz]) -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into(), line([0.0, 0.0], [0.0, -13.0]), line([0.0, -28.0], [0.0, -40.0])];
    s.extend([WEISS.to_string(), rect(-15.0, -28.0, 30.0, 15.0), LEER.into()]);
    let (sp, extra, bottom) = spiegel(plaetze);
    s.extend(sp);
    let fields = vec![feld("sKen", [-72.0, -32.0, 52.0, 18.0], 18.0, 2), feld("sTyp", [-65.0, -52.0, 60.0, 12.0], 12.0, 2)];
    let mut sym = spec(id, name, "MKon_K", typ, s, vec![], fields, vec![pin_r("A1", 0.0, 0.0, -12.0), pin_r("A2", 0.0, -40.0, -3.0)], [-18.0, bottom, 36.0, -bottom]);
    sym.extra = extra;
    sym
}

pub(super) const HAUPT: [Platz; 3] = [Platz("L1_0", &["1", "2"]), Platz("L2_0", &["3", "4"]), Platz("L3_0", &["5", "6"])];
