//! Kompaktes Binärformat der Zeichenliste eines Blatts (Kern → Oberfläche).
//!
//! Little Endian. Kopf: `MSP1`, Papier[4], Rahmen[4], Nullpunkt[2], Raster (alle f32), Anzahl Einträge (u32).
//! Eintrag: Art (u8), Objekt (i32, -1 = Formular), dann je Art:
//! - 0 Pfad: Merker (u8: 1 geschlossen, 2 Strich, 4 Füllung, 8 Muster), Punkte (u32 n, f32 2n),
//!   Strich: Breite f32, RGB, Strichmuster (u8 n, f32 n); Füllung: RGB
//! - 1 Text: Ursprung x/y, Breite, Höhe, Grösse, Zeilenabstand, Drehung (f32), Ausrichtung (i8),
//!   Merker (u8: 1 fett, 2 kursiv), RGB, Text, Schrift (je u32 Länge + UTF-8), Zeichenabstand (f32)
//! - 2 Platzhalter: Rechteck (f32 4), Beschriftung
//! - 3 Bild: Rechteck (f32 4), Breite, Höhe (u32), RGBA

use crate::draw::tools::InputOut;
use msformat::doc::PageHeader;
use msformat::draw::{Color, Fill, Item, Prim, P};
use serde::Serialize;

/// Antwort auf eine Eingabe für die Brücke (Tempo-Plan P5): grosse Felder, die sich seit der letzten Antwort nicht
/// geändert haben (Auswahl, Anhaltspunkte, Griffe, beim Ziehen die versteckten Objekte), kommen leer und stehen in
/// `same`; die Oberfläche (`core.input` in `ipc.ts`) setzt sie aus ihrer letzten Antwort ein. Beim Ziehen eines Blocks
/// sind das 8,6 statt 1,5 kB je Bewegung. Weggelassen wird nur, wenn die Oberfläche die letzte Antwort hat (`have`).
#[derive(Serialize)]
pub struct InputWire {
    /// Nummer dieser Antwort (ab 1)
    pub seq: u64,
    /// Felder, die gleich sind wie in der Antwort `have` und deshalb leer kommen
    pub same: Vec<&'static str>,
    #[serde(flatten)]
    pub out: InputOut,
}

/// Was die letzte Antwort an grossen Feldern trug.
#[derive(Default)]
pub struct InputSent {
    seq: u64,
    selection: Vec<kxmodel::ElementId>,
    grips: Vec<(P, u8)>,
    handles: Vec<(P, u8)>,
    hidden: Option<Vec<kxmodel::ElementId>>,
}

/// Ein Feld leeren, wenn es gleich ist wie zuletzt gesendet (und nicht leer); sonst als zuletzt gesendet merken.
fn strip<T: Clone + PartialEq>(base: bool, name: &'static str, same: &mut Vec<&'static str>, sent: &mut Vec<T>, cur: &mut Vec<T>) {
    if base && !cur.is_empty() && sent == cur {
        cur.clear();
        same.push(name);
    } else {
        *sent = cur.clone();
    }
}

impl InputSent {
    /// Die Antwort für die Brücke; `have` ist die Nummer der letzten Antwort, die die Oberfläche bekommen hat (0: keine).
    pub fn wire(&mut self, mut out: InputOut, have: u64) -> InputWire {
        let base = have != 0 && have == self.seq;
        let mut same = Vec::new();
        strip(base, "selection", &mut same, &mut self.selection, &mut out.selection);
        strip(base, "grips", &mut same, &mut self.grips, &mut out.grips);
        strip(base, "handles", &mut same, &mut self.handles, &mut out.handles);
        // versteckte Objekte nur von Ziehen zu Ziehen; ohne Ziehen in der letzten Antwort gibt es nichts zum Einsetzen
        match out.drag.as_mut() {
            Some(d) => {
                let mut sent = self.hidden.take().unwrap_or_default();
                strip(base, "drag.hidden", &mut same, &mut sent, &mut d.hidden);
                self.hidden = Some(sent);
            }
            None => self.hidden = None,
        }
        self.seq += 1;
        InputWire { seq: self.seq, same, out }
    }
}

struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f(&mut self, v: f64) {
        self.0.extend_from_slice(&(v as f32).to_le_bytes());
    }
    fn rgb(&mut self, c: Color) {
        self.0.extend_from_slice(&[c.0, c.1, c.2]);
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
}

pub fn encode_page(h: &PageHeader, items: &[Item]) -> Vec<u8> {
    let mut w = W(Vec::with_capacity(items.len() * 48 + 64));
    w.0.extend_from_slice(b"MSP1");
    for v in h.paper.iter().chain(h.frame.iter()).chain(h.zero.iter()) {
        w.f(*v);
    }
    w.f(h.grid);
    w.u32(items.len() as u32);
    for it in items {
        let obj = it.obj.map(|o| msformat::model::handle(o) as i32).unwrap_or(-1);
        match &it.prim {
            Prim::Path { pts, closed, stroke, fill } => {
                w.u8(0);
                w.i32(obj);
                let mut flags = 0u8;
                if *closed {
                    flags |= 1;
                }
                if stroke.is_some() {
                    flags |= 2;
                }
                match fill {
                    Some(Fill::Solid(_)) => flags |= 4,
                    Some(Fill::Pattern(_)) => flags |= 8,
                    None => {}
                }
                w.u8(flags);
                w.u32(pts.len() as u32);
                for p in pts {
                    w.f(p[0]);
                    w.f(p[1]);
                }
                if let Some(s) = stroke {
                    w.f(s.width);
                    w.rgb(s.color);
                    w.u8(s.dash.len().min(255) as u8);
                    for d in s.dash.iter().take(255) {
                        w.f(*d);
                    }
                }
                match fill {
                    Some(Fill::Solid(c)) | Some(Fill::Pattern(c)) => w.rgb(*c),
                    None => {}
                }
            }
            Prim::Text { origin, w: tw, h: th, text, size, just, bold, italic, line, rotate, color, font, kern } => {
                w.u8(1);
                w.i32(obj);
                for v in [origin[0], origin[1], *tw, *th, *size, *line, *rotate] {
                    w.f(v);
                }
                w.u8(*just as i8 as u8);
                w.u8(u8::from(*bold) | (u8::from(*italic) << 1));
                w.rgb(*color);
                w.str(text);
                w.str(font);
                // Zeichenabstand (Bruchteil der Schriftgrösse), am Ende angehängt
                w.f(*kern);
            }
            Prim::Placeholder { rect, label } => {
                w.u8(2);
                w.i32(obj);
                for v in rect {
                    w.f(*v);
                }
                w.str(label);
            }
            Prim::Image { rect, raster } => {
                w.u8(3);
                w.i32(obj);
                for v in rect {
                    w.f(*v);
                }
                w.u32(raster.w);
                w.u32(raster.h);
                w.0.extend_from_slice(&raster.rgba);
            }
        }
    }
    w.0
}
