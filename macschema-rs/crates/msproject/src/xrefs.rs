//! Verweise Prinzipschema ↔ Stromlaufplan (Plan `docs/eigenstaendig-durchgaengig-plan.md`, A2 bis A5).
//!
//! * **Verknüpfung:** eine Textgruppe am Prinzip-Symbol ([`PrincipleLabel`]) meint ein Elektro-Gerät über die AKS (wie
//!   bisher) oder ausdrücklich über das Gerät selbst (`ken`, für Fühler wie „-B7“ ohne AKS).
//! * **Papier:** im Prinzip steht in der Gruppe `{bmk}` und `{verweis.elektro}` („/12.3“); am Elektro-Gerät steht ein
//!   eigener Text `{verweis.prinzip}` („/3.4“). Beides sind gewöhnliche Texte im `.ewf`: auch ohne Programm lesbar, und
//!   andere Programme zeigen und drucken sie. Format nach IEC 61082, nur ASCII.
//! * **Nachführen:** die Texte am Elektro-Gerät sind Gruppen mit einer Zeile ([`PrincipleLabel`] in
//!   `PlantModel::elec_refs`, Schlüssel `#SYM<n>`) und folgen mit denselben Regeln wie die Prinzip-Gruppen
//!   ([`crate::princlabel::follow`]): verschoben mit dem Gerät, neuer Wert, von Hand Getipptes bleibt.
//! * **Klick und PDF:** [`text_targets`] sagt, wohin ein solcher Text zeigt.

use crate::labels::place_refs;
use crate::princlabel::{page_of_sym, symb_geometry, LineRec, PrincipleLabel, PrincipleTemplate, Side};
use msformat::session::chantext::ChanReport;
use msformat::session::Session;
use std::collections::HashMap;

/// Name der Vorlage des Verweistexts am Elektro-Gerät.
pub const ELEC_TEMPLATE: &str = "Verweis ins Prinzip";

/// Abstand zur untersten Zeile der Gerätetexte und Textgrösse (pt).
const LINE_H: f64 = 11.0;
const SIZE: f64 = 9.0;
/// Wie genau ein Text dort stehen muss, wo der Datensatz sagt (pt).
const TOL: f64 = 1.2;

/// Die Vorlage des Verweistexts am Elektro-Gerät: eine Zeile „/3.4“.
pub fn elec_template() -> PrincipleTemplate {
    PrincipleTemplate { name: ELEC_TEMPLATE.into(), applies: vec![], lines: vec!["{verweis.prinzip}".into()], size: SIZE, side: Side::Below }
}

fn dp(v: f64) -> i64 {
    (v * 10.0).round() as i64
}

fn pt(v: i64) -> f64 {
    v as f64 / 10.0
}

/// Das Gerät (Kennzeichen), das eine Darstellung selbst trägt.
pub fn ken_of_sym(s: &Session, sym: kxmodel::PlacementId) -> Option<kxmodel::DeviceId> {
    s.devices().placement(sym)?.device
}

/// Hauptsymbole des Geräts `ken`, nach Kennung; ohne Hauptsymbol alle seine Darstellungen.
pub fn syms_of_ken(s: &Session, ken: kxmodel::DeviceId) -> Vec<kxmodel::PlacementId> {
    let devs = s.devices();
    let all: Vec<&kxmodel::PlacementInfo> = devs.placements_of(ken).collect();
    let main = all.iter().any(|p| p.role == kxmodel::Role::Main);
    all.iter().filter(|p| !main || p.role == kxmodel::Role::Main).map(|p| p.id).collect()
}

/// Die Elektro-Hauptsymbole, die eine Prinzip-Gruppe meint (nie Symbole auf Prinzipblättern).
pub fn elec_syms_of(s: &Session, chan: &ChanReport, l: &PrincipleLabel) -> Vec<kxmodel::PlacementId> {
    let mut v: Vec<kxmodel::PlacementId> = match l.ken {
        // native: das Hauptsymbol, zu dem das Teilsymbol gehört (auch wenn es in EWF neu verknüpft wurde)
        _ if l.native => s.devices().placement(l.sym).and_then(|p| p.master).into_iter().collect(),
        Some(k) => syms_of_ken(s, k),
        None if !l.aks.trim().is_empty() => chan.devices.iter().filter(|(_, a)| a.eq_ignore_ascii_case(l.aks.trim())).map(|(d, _)| *d).collect(),
        None => vec![],
    };
    v.retain(|d| {
        let pg = page_of_sym(s, *d);
        pg != 0 && !s.is_principle_sheet(pg)
    });
    v.sort();
    v.dedup();
    v
}

/// Eine Verknüpfung: Prinzip-Symbol (Blatt, `Sym`) und die Elektro-Geräte dazu.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub princ_page: i64,
    pub princ_sym: kxmodel::PlacementId,
    pub elec: Vec<kxmodel::PlacementId>,
}

/// Alle Verknüpfungen der Prinzip-Gruppen.
pub fn links(s: &Session, chan: &ChanReport, labels: &[PrincipleLabel]) -> Vec<Link> {
    labels.iter().map(|l| Link { princ_page: l.page, princ_sym: l.sym, elec: elec_syms_of(s, chan, l) }).filter(|k| !k.elec.is_empty()).collect()
}

fn key_of(sym: kxmodel::PlacementId) -> String {
    format!("#SYM{sym}")
}

fn lage_of(s: &Session, sym: kxmodel::PlacementId) -> Option<String> {
    s.devices().placement(sym).map(|p| p.location.clone()).filter(|l| !l.is_empty())
}

/// Werte der Verweistexte am Elektro-Gerät: `#SYM<n>` → `verweis.prinzip` („/3.4“, mehrere Prinzip-Darstellungen „/3.4, /5.1“).
pub fn elec_values(s: &Session, links: &[Link]) -> HashMap<String, HashMap<String, String>> {
    let mut places: HashMap<kxmodel::PlacementId, Vec<String>> = HashMap::new();
    for k in links {
        let Some(l) = lage_of(s, k.princ_sym) else { continue };
        for d in &k.elec {
            let v = places.entry(*d).or_default();
            if !v.contains(&l) {
                v.push(l.clone());
            }
        }
    }
    places
        .into_iter()
        .map(|(d, mut v)| {
            v.sort();
            let mut m = HashMap::new();
            m.insert("verweis.prinzip".to_string(), place_refs(&v));
            (key_of(d), m)
        })
        .collect()
}

/// Wo der Verweistext am Gerät steht: unter der untersten Zeile der Gerätetexte (Kennzeichen, Typ …), bündig mit dem
/// Kennzeichen; ohne Texte rechts unter dem Symbol. Liefert Ursprung des Symbols, Lage relativ dazu (0,1 pt) und die
/// Schriftgrösse: vier Fünftel des Kennzeichens (Höhe seines Rahmens), damit der Verweis auf Papier gut lesbar ist.
fn place_for(s: &Session, page: i64, sym: kxmodel::PlacementId) -> Option<([f64; 2], [i64; 2], f64)> {
    let (origin, rect) = symb_geometry(s, page, sym)?;
    let (m, x) = (s.model(page)?, s.ewf(page)?);
    // Rahmen, ob Kennzeichen, ob rechtsbündig (`tjust 2`)
    let texts: Vec<([f64; 4], bool, bool)> = m
        .texts_of(sym)
        .filter(|t| t.field != kxmodel::Field::Pin && t.field != kxmodel::Field::Label && !t.text.trim().is_empty())
        .filter_map(|t| x.rect(t.id).map(|r| (r, t.field == kxmodel::Field::Tag, t.align == Some(kxmodel::Align::Right))))
        .collect();
    let size = texts.iter().find(|t| t.1).map(|t| (t.0[3] * 0.8).round().clamp(SIZE, 18.0)).unwrap_or(SIZE);
    // eine Zeile tiefer: so viel, wie die Schrift hoch ist, mindestens die gewohnte Zeilenhöhe
    let step = LINE_H.max(size + 1.0);
    let at = if texts.is_empty() {
        [rect[0] + rect[2] + 4.0, rect[1] - step]
    } else {
        // bündig mit dem Kennzeichen; steht es rechtsbündig am Symbol, endet auch der Verweis dort (gemessen an
        // einem üblichen Verweis „/100.10“), sonst ragte er ins Symbol
        let x = match texts.iter().find(|t| t.1) {
            Some((r, _, true)) => r[0] + r[2] - msformat::draw::text_width("/100.10", size),
            Some((r, _, false)) => r[0],
            None => texts.iter().map(|t| t.0[0]).fold(f64::INFINITY, f64::min),
        };
        let low = texts.iter().map(|t| t.0[1]).fold(f64::INFINITY, f64::min);
        [x, low - step]
    };
    Some((origin, [dp(at[0] - origin[0]), dp(at[1] - origin[1])], size))
}

/// Ein Datensatz je verknüpftem Elektro-Gerät (der Text selbst entsteht in [`crate::princlabel::follow`]). Ein Gerät, das
/// auf ein anderes Blatt gewandert ist, bekommt einen neuen Datensatz. Datensätze nicht mehr verknüpfter Geräte bleiben:
/// ihr Text wird nicht still gelöscht (Prüfung „Verweise“). Liefert die Zahl neuer Datensätze.
pub fn sync_elec(s: &Session, links: &[Link], recs: &mut Vec<PrincipleLabel>) -> usize {
    let mut n = 0;
    let mut wanted: Vec<kxmodel::PlacementId> = links.iter().flat_map(|k| k.elec.iter().copied()).collect();
    wanted.sort();
    wanted.dedup();
    for d in wanted {
        let page = page_of_sym(s, d);
        if page == 0 {
            continue;
        }
        recs.retain(|r| !(r.sym == d && r.page != page));
        if recs.iter().any(|r| r.sym == d && r.page == page) {
            continue;
        }
        let Some((origin, rel, size)) = place_for(s, page, d) else { continue };
        recs.push(PrincipleLabel {
            page,
            sym: d,
            aks: key_of(d),
            ken: None,
            native: false,
            template: ELEC_TEMPLATE.into(),
            at: [dp(origin[0]), dp(origin[1])],
            lines: vec![LineRec { text: String::new(), prev: String::new(), rel, size: dp(size) }],
        });
        n += 1;
    }
    n
}

/// Liegt die Zeile eines Datensatzes an Objekt `idx` (freier Text, linke untere Ecke an der gemerkten Stelle)?
fn line_at(s: &Session, l: &PrincipleLabel, id: kxmodel::ElementId) -> bool {
    let Some(m) = s.model(l.page) else { return false };
    let kxmodel::What::Text(k) = m.what(id) else { return false };
    let Some(t) = m.texts.get(*k) else { return false };
    let r = t.at;
    let Some((origin, _)) = symb_geometry(s, l.page, l.sym) else { return false };
    let text = t.text.clone();
    l.lines.iter().filter(|x| !x.text.is_empty()).any(|x| {
        let p = [origin[0] + pt(x.rel[0]), origin[1] + pt(x.rel[1])];
        (r[0] - p[0]).abs() <= TOL && (r[1] - p[1]).abs() <= TOL && is_place_text(&text)
    })
}

/// Ein Verweistext: enthält „/<Ziffer>“ (z.B. „/12.3“ oder „-B7 /12.3“).
pub fn is_place_text(t: &str) -> bool {
    let b = t.as_bytes();
    b.windows(2).any(|w| w[0] == b'/' && w[1].is_ascii_digit())
}

/// Wohin der Text `idx` auf Blatt `page` zeigt (Klick, PDF-Link): Blatt und `Sym` der Gegenseite. Leer, wenn es kein
/// Verweistext einer Verknüpfung ist.
pub fn text_targets(s: &Session, chan: &ChanReport, labels: &[PrincipleLabel], elec: &[PrincipleLabel], page: i64, id: kxmodel::ElementId) -> Vec<(i64, kxmodel::PlacementId)> {
    if let Some(l) = labels.iter().find(|l| l.page == page && line_at(s, l, id)) {
        return elec_syms_of(s, chan, l).into_iter().map(|d| (page_of_sym(s, d), d)).collect();
    }
    if let Some(r) = elec.iter().find(|r| r.page == page && line_at(s, r, id)) {
        return links(s, chan, labels).into_iter().filter(|k| k.elec.contains(&r.sym)).map(|k| (k.princ_page, k.princ_sym)).collect();
    }
    vec![]
}

/// Alle Verweistexte eines Blatts mit Ziel (für die PDF-Links): Objekt und (Blatt, `Sym`) des ersten Ziels.
pub fn page_texts(s: &Session, chan: &ChanReport, labels: &[PrincipleLabel], elec: &[PrincipleLabel], page: i64) -> Vec<(kxmodel::ElementId, (i64, kxmodel::PlacementId))> {
    let Some(m) = s.model(page) else { return vec![] };
    let cand: Vec<kxmodel::ElementId> = m.texts.iter().filter(|t| is_place_text(&t.text)).map(|t| t.id).collect();
    let mut out = Vec::new();
    for i in cand {
        if let Some(t) = text_targets(s, chan, labels, elec, page, i).into_iter().next() {
            out.push((i, t));
        }
    }
    out
}

/// Was die Prüfung „Verweise“ findet.
#[derive(Clone, Debug, PartialEq)]
pub enum XrefKind {
    /// ein Verweistext wurde von Hand überschrieben
    TypedOver,
    /// Verweistext am Gerät, dessen Prinzip-Verknüpfung es nicht mehr gibt
    Orphan,
    /// das verknüpfte Elektro-Gerät gibt es nicht mehr
    DeviceGone,
    /// ein Prinzip-Symbol ohne Verknüpfung, neben dem das Kennzeichen eines Geräts steht
    Suggest,
}

/// Korrektur eines Befunds.
#[derive(Clone, Debug, PartialEq)]
pub enum XrefFix {
    SetText {
        page: i64,
        obj: kxmodel::ElementId,
        text: String,
    },
    Delete {
        page: i64,
        obj: kxmodel::ElementId,
    },
    /// Prinzip-Symbol (`page`, `sym`) mit dem Gerät `ken` verknüpfen
    Link {
        page: i64,
        sym: kxmodel::PlacementId,
        ken: kxmodel::DeviceId,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct XrefFinding {
    pub kind: XrefKind,
    pub page: i64,
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    pub fix: Option<XrefFix>,
}

fn text_at(s: &Session, page: i64, p: [f64; 2]) -> Option<kxmodel::ElementId> {
    let m = s.model(page)?;
    m.texts.iter().find(|t| t.placement.is_none() && (t.at[0] - p[0]).abs() <= TOL && (t.at[1] - p[1]).abs() <= TOL).map(|t| t.id)
}

/// Verweistexte prüfen. `pvals`: Werte der Prinzip-Gruppen ([`crate::princlabel::collect_values`]).
pub fn findings(s: &Session, chan: &ChanReport, labels: &[PrincipleLabel], elec: &[PrincipleLabel], pvals: &HashMap<String, HashMap<String, String>>, ptpls: &[PrincipleTemplate]) -> Vec<XrefFinding> {
    let mut out = Vec::new();
    let lk = links(s, chan, labels);
    let evals = elec_values(s, &lk);
    let etpl = elec_template();
    // überschriebene Verweistexte (am Gerät und in der Prinzip-Gruppe), Verweise ohne Gegenstück
    let check = |l: &PrincipleLabel, tpl: &PrincipleTemplate, vals: Option<&HashMap<String, String>>, orphan: bool, out: &mut Vec<XrefFinding>| {
        let Some((origin, _)) = symb_geometry(s, l.page, l.sym) else { return };
        for (i, rec) in l.lines.iter().enumerate() {
            let pattern = tpl.lines.get(i).map(String::as_str).unwrap_or("");
            if rec.text.is_empty() || !pattern.contains("{verweis.") {
                continue;
            }
            let p = [origin[0] + pt(rec.rel[0]), origin[1] + pt(rec.rel[1])];
            let Some(obj) = text_at(s, l.page, p) else { continue };
            let cur = s.doc(l.page).and_then(|d| d.obj(obj)).and_then(|o| o.text()).unwrap_or_default();
            let wanted = vals.map(|v| crate::labels::render(pattern, v)).unwrap_or_default();
            if orphan && is_place_text(&cur) {
                out.push(XrefFinding {
                    kind: XrefKind::Orphan,
                    page: l.page,
                    objs: vec![obj],
                    at: Some(p),
                    text: format!("Verweis „{cur}“ ohne Gegenstück im Prinzipschema"),
                    fix: Some(XrefFix::Delete { page: l.page, obj }),
                });
            } else if !wanted.is_empty() && cur != wanted && cur != rec.text && cur != rec.prev {
                out.push(XrefFinding {
                    kind: XrefKind::TypedOver,
                    page: l.page,
                    objs: vec![obj],
                    at: Some(p),
                    text: format!("Verweis von Hand geändert: „{cur}“, richtig wäre „{wanted}“"),
                    fix: Some(XrefFix::SetText { page: l.page, obj, text: wanted }),
                });
            }
        }
    };
    let linked: Vec<kxmodel::PlacementId> = lk.iter().flat_map(|k| k.elec.iter().copied()).collect();
    for r in elec {
        check(r, &etpl, evals.get(&r.aks), !linked.contains(&r.sym), &mut out);
    }
    for l in labels {
        let tpl = ptpls.iter().find(|t| t.name == l.template).or_else(|| ptpls.first());
        if let Some(tpl) = tpl {
            check(l, tpl, pvals.get(&crate::princlabel::label_key(l)), false, &mut out);
        }
        let gone = if l.native {
            s.devices().placement(l.sym).and_then(|p| p.master).and_then(|m| s.devices().placement(m).map(|_| ())).is_none()
        } else {
            l.ken.is_some_and(|k| syms_of_ken(s, k).is_empty())
        };
        {
            if gone {
                let at = symb_geometry(s, l.page, l.sym).map(|g| g.0);
                out.push(XrefFinding {
                    kind: XrefKind::DeviceGone,
                    page: l.page,
                    objs: vec![],
                    at,
                    text: "Das verknüpfte Elektro-Gerät gibt es nicht mehr (gelöscht?): neu verknüpfen oder Verknüpfung lösen".into(),
                    fix: None,
                });
            }
        }
    }
    // Vorschläge: Prinzip-Symbol ohne Gruppe, daneben ein freier Text mit dem Kennzeichen eines Elektro-Geräts („B7“, „-B7“)
    if s.project().is_none() {
        return out;
    }
    let devs = s.devices();
    let mut tags: HashMap<String, Vec<kxmodel::DeviceId>> = HashMap::new();
    for k in devs.devices() {
        let txt = k.tag.to_ascii_uppercase();
        if txt.is_empty() {
            continue;
        }
        let ken = k.id;
        if syms_of_ken(s, ken).iter().any(|d| !s.is_principle_sheet(page_of_sym(s, *d))) {
            tags.entry(txt).or_default().push(ken);
        }
    }
    for (page, _) in s.page_list() {
        if !s.is_principle_sheet(page) {
            continue;
        }
        let (Some(m), Some(x)) = (s.model(page), s.ewf(page)) else { continue };
        for d in &m.devices {
            let Some(sym) = d.placement else { continue };
            if labels.iter().any(|l| l.page == page && l.sym == sym) || devs.placement(sym).is_some_and(|p| p.master.is_some()) {
                continue;
            }
            let Some((origin, rect)) = symb_geometry(s, page, sym) else { continue };
            let c = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0];
            let near = m.texts.iter().filter_map(|t| {
                let r = x.rect(t.id)?;
                let tc = [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
                let d = ((tc[0] - c[0]).powi(2) + (tc[1] - c[1]).powi(2)).sqrt();
                (d <= 80.0).then(|| (d, t.text.clone()))
            });
            let best = near
                .filter_map(|(d, txt)| {
                    let key = txt.trim().trim_start_matches('-').to_ascii_uppercase();
                    let kens = tags.get(&key)?;
                    (kens.len() == 1).then(|| (d, txt.trim().to_string(), kens[0]))
                })
                .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            if let Some((_, txt, ken)) = best {
                out.push(XrefFinding {
                    kind: XrefKind::Suggest,
                    page,
                    objs: vec![],
                    at: Some(origin),
                    text: format!("Prinzip-Symbol mit „{txt}“ daneben: wahrscheinlich das Gerät {txt} im Stromlaufplan, verknüpfen?"),
                    fix: Some(XrefFix::Link { page, sym, ken }),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_text_is_found_only_with_a_digit_after_the_slash() {
        assert!(is_place_text("/12.3"));
        assert!(is_place_text("-B7 /12.3"));
        assert!(!is_place_text("L01/TF"));
        assert!(!is_place_text("24 V AC"));
    }
}
