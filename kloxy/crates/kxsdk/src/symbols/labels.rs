//! Label templates ("Beschriftungsvorlagen", plan E/C3): per kind of symbol,
//! which text stands in which free field, made from the device's properties
//! (`{aggregat.name}`, `{artikel.bezeichnung}`, `{geraet.aks}` …).
//!
//! * Only free fields are written: `sBez`, `sTx2`…`sTx4`, `sBem`. BMK, type and place are kept by
//!   EWF itself, `sTx1` holds the AKS (the source of the links, see `chantext`).
//! * The texts stay ordinary texts in the `.ewf`. Which ones are generated is not stored: like the
//!   channel texts, [`LabelBaseline`] knows the state after the last processed edit and lets texts
//!   follow only where the text still was the generated one. Typed texts are never overwritten.
//! * A template asking for a field the symbol does not have is reported (the symbol needs the field,
//!   symbol editor C6).
//!
//! Stored in the company profile (`CompanyProfile::labels`), the same for the whole team.

use crate::sync::SyncStore;
use kxewf::library::Article;
use kxewf::session::chantext::ChanReport;
use kxewf::session::chantext::TextFix;
use kxewf::session::nets::Potentials;
use kxewf::session::Session;
use kxmodel::Field;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Fields a template may write.
pub const FIELDS: &[(&str, &str)] = &[("sBez", "Bezeichnung"), ("sTx2", "Text 2"), ("sTx3", "Text 3"), ("sTx4", "Text 4"), ("sBem", "Bemerkung")];

/// Placeholders offered in the editor (key, meaning).
pub const PLACEHOLDERS: &[(&str, &str)] = &[
    ("aks", "AKS des Geräts (L01.TF21)"),
    ("bmk", "Betriebsmittelkennzeichen (-B1)"),
    ("typ", "Artikeltyp"),
    ("artikel.bezeichnung", "Bezeichnung aus den Artikeldaten"),
    ("artikel.hersteller", "Hersteller aus den Artikeldaten"),
    ("aggregat", "Spaltentitel (TF21 Vorlauffühler)"),
    ("aggregat.code", "Aggregat-Code (TF21)"),
    ("aggregat.name", "Aggregat-Name (Vorlauffühler)"),
    ("anlage", "Anlage des Blatts"),
    ("ort", "Ort des Blatts"),
    ("lage", "Blatt.Pfad"),
    ("verweis.prinzip", "Verweis auf das Prinzipschema (/70.3 = Blatt 70, Spalte 3), leer ohne Prinzip-Symbol"),
    ("artikel.<Spalte>", "jede Spalte der Artikeldaten, z.B. {artikel.leistung p}"),
    ("datenpunkt", "Datenpunkt-Text eines Kanals (L01.TF21.MW01)"),
    ("geraet.…", "bei Kanälen: Eigenschaft des angeschlossenen Geräts, z.B. {geraet.aggregat.name}"),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LabelField {
    /// `sBez`, `sTx2` …
    pub field: String,
    /// text with placeholders: `{aggregat.name}`
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LabelTemplate {
    pub name: String,
    /// which symbols: words of the library name ("Fühler"), a kind letter as `=B`, or `Kanal` for I/O boxes
    pub applies: Vec<String>,
    pub fields: Vec<LabelField>,
}

impl LabelTemplate {
    fn matches(&self, symbol: &kxmodel::PlacementFacts) -> bool {
        let name = symbol.name.to_lowercase();
        self.applies.iter().map(|a| a.trim()).filter(|a| !a.is_empty()).any(|a| {
            if let Some(l) = a.strip_prefix('=') {
                symbol.role == kxmodel::Role::Main && symbol.family.letter().eq_ignore_ascii_case(l.trim())
            } else if a.eq_ignore_ascii_case("kanal") {
                symbol.is_channel()
            } else {
                name.contains(&a.to_lowercase())
            }
        })
    }
}

/// The templates a new company profile starts with.
pub fn starter_templates() -> Vec<LabelTemplate> {
    let f = |field: &str, text: &str| LabelField { field: field.into(), text: text.into() };
    vec![
        LabelTemplate { name: "Fühler und Wächter".into(), applies: vec!["Fühler".into(), "=B".into()], fields: vec![f("sBez", "{aggregat.name}"), f("sBem", "{artikel.bezeichnung}")] },
        // EWF practice (sample project): the Bezeichnung of a motor holds its rating, "8,5kW 30A"
        LabelTemplate { name: "Motoren und Antriebe".into(), applies: vec!["=M".into()], fields: vec![f("sBez", "{artikel.leistung p} {artikel.strom i}")] },
        LabelTemplate { name: "I/O-Kasten".into(), applies: vec!["Kanal".into()], fields: vec![f("sTx2", "{geraet.aggregat.name}")] },
    ]
}

#[derive(Clone, Debug, PartialEq)]
pub enum LabelKind {
    /// the field does not say what the template makes of it
    Differs,
    /// the template wants a field the symbol does not have
    NoField,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LabelFinding {
    pub kind: LabelKind,
    pub page: i64,
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    pub fix: Option<(String, Vec<TextFix>)>,
    /// what the field says now (empty for `NoField`)
    pub current: String,
    /// library id of the symbol (`ETB005`), to open it in the symbol editor
    pub symbol: String,
}

/// One templated field: where it is, what it says, what the template makes of it.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelValue {
    pub page: i64,
    pub obj: kxmodel::ElementId,
    pub text: String,
    pub rendered: String,
}

#[derive(Clone, Debug, Default)]
pub struct LabelReport {
    pub findings: Vec<LabelFinding>,
    /// (sym, field) → value
    pub values: HashMap<(kxmodel::PlacementId, String), LabelValue>,
}

/// Replaces `{key}` by `vals[key]` (missing: empty), tidies spaces.
/// Reference text after IEC 61082 from locations ("12.3"): `/12.3`, several `/12.3, /14.1`, from the third on `/12.3, /14.1 …`.
/// ASCII only, so the PDF (WinAnsi) prints it without replacement characters. Empty without a location.
pub fn place_refs(places: &[String]) -> String {
    let v: Vec<String> = places.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).map(|p| format!("/{p}")).collect();
    match v.len() {
        0 => String::new(),
        1 | 2 => v.join(", "),
        _ => format!("{} ...", v[..2].join(", ")),
    }
}

pub fn render(pattern: &str, vals: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        match rest[a..].find('}') {
            Some(b) => {
                let key = rest[a + 1..a + b].trim().to_lowercase();
                out.push_str(vals.get(&key).map(|s| s.as_str()).unwrap_or(""));
                rest = &rest[a + b + 1..];
            }
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// Checks all templated fields of an EWF session.
pub fn label_report(s: &Session, pot: &Potentials, chan: &ChanReport, templates: &[LabelTemplate], articles: &[Article]) -> LabelReport {
    label_report_of(s, pot, chan, templates, articles, &|_| String::new())
}

/// [`label_report`] with the reference to the principle diagram: `prinzip` gives the text for an AKS
/// (`Prinzip 70.3`, empty if the aggregate is not drawn in a principle diagram).
pub fn label_report_of(s: &Session, pot: &Potentials, chan: &ChanReport, templates: &[LabelTemplate], articles: &[Article], prinzip: &dyn Fn(&str) -> String) -> LabelReport {
    let texts = s.sym_texts();
    label_report_with(&LabelSources { store: s, texts: &texts, pot, chan, templates, articles, prinzip })
}

/// What the label check reads of a project, whatever format it is in: the store for sheets, devices and tags, the
/// symbols and texts of all placements, the nets and the channel report.
pub struct LabelSources<'a> {
    pub store: &'a dyn SyncStore,
    pub texts: &'a kxmodel::symtexts::SymTexts,
    pub pot: &'a Potentials,
    pub chan: &'a ChanReport,
    pub templates: &'a [LabelTemplate],
    pub articles: &'a [Article],
    /// the reference to the principle diagram for an AKS (`Prinzip 70.3`, empty if it is not drawn in one)
    pub prinzip: &'a dyn Fn(&str) -> String,
}

/// Checks all templated fields of the project `src` reads.
pub fn label_report_with(src: &LabelSources) -> LabelReport {
    let LabelSources { store: s, texts: st, pot, chan, templates, articles, prinzip } = *src;
    // text fields and boxes of every symbol (sheet facts, once per state)
    let symb = &st.symb;
    let devs = s.devices();
    // once per sheet and only for sheets with a templated symbol: plant, place and function titles; per symbol this
    // would be quadratic
    type PageInfo = (String, String, Vec<kxewf::session::structure::PageFunction>);
    let page_info: std::cell::RefCell<HashMap<i64, std::rc::Rc<PageInfo>>> = Default::default();
    let info_of = |n: i64| -> std::rc::Rc<PageInfo> {
        page_info
            .borrow_mut()
            .entry(n)
            .or_insert_with(|| {
                let (plant, place) = crate::plant::sheets::plant_and_place(s, n).unwrap_or_default();
                std::rc::Rc::new((plant, place, crate::plant::sheets::page_functions(s, n)))
            })
            .clone()
    };
    let field_text = |sym: kxmodel::PlacementId, field: &Field| st.text(sym, field).map(str::to_string).unwrap_or_default();
    let by_typ: HashMap<String, &Article> = articles.iter().map(|a| (a.typ.trim().to_lowercase(), a)).collect();
    let values_of = |sym: kxmodel::PlacementId| -> HashMap<String, String> {
        let mut v: HashMap<String, String> = HashMap::new();
        let page = symb.get(&sym).map(|x| x.0).unwrap_or(0);
        let aks_here = chan.devices.get(&sym).cloned().unwrap_or_default();
        v.insert("verweis.prinzip".into(), if aks_here.is_empty() { String::new() } else { prinzip(&aks_here) });
        v.insert("aks".into(), aks_here);
        let bmk = s.tag_of(sym, page);
        v.insert("bmk".into(), if bmk.starts_with("Sym ") { String::new() } else { bmk });
        let typ = field_text(sym, &Field::Type).trim().to_string();
        if let Some(a) = by_typ.get(&typ.to_lowercase()) {
            v.insert("artikel.bezeichnung".into(), a.name.clone());
            v.insert("artikel.hersteller".into(), a.maker.clone());
            for (k, val) in &a.fields {
                v.entry(format!("artikel.{}", k.trim().to_lowercase())).or_insert_with(|| val.clone());
            }
        }
        v.insert("typ".into(), typ);
        let info = info_of(page);
        let (plant, place, fns) = (&info.0, &info.1, &info.2);
        v.insert("anlage".into(), plant.trim().trim_matches('-').to_string());
        v.insert("ort".into(), place.trim().trim_matches('-').to_string());
        let lage = devs.placement(sym).map(|p| p.location.clone()).unwrap_or_default();
        let column = lage.rsplit('.').next().and_then(|c| c.parse::<i64>().ok()).unwrap_or(0);
        let title = fns.iter().find(|f| f.column == column).or_else(|| fns.iter().rfind(|f| f.column <= column)).map(|f| f.title.clone()).unwrap_or_default();
        let (code, name) = split_title(&title);
        v.insert("aggregat".into(), title.clone());
        v.insert("aggregat.code".into(), code);
        v.insert("aggregat.name".into(), name);
        v.insert("lage".into(), lage);
        v
    };

    let mut report = LabelReport::default();
    type NoFieldKey = (String, String, String);
    type NoFieldInfo = (usize, i64, Vec<kxmodel::ElementId>, Option<[f64; 2]>, String);
    let mut nofield: BTreeMap<NoFieldKey, NoFieldInfo> = BTreeMap::new();
    let mut syms: Vec<kxmodel::PlacementId> = symb.keys().copied().collect();
    syms.sort();
    for sym in syms {
        let Some(symbol) = pot.fact(sym) else { continue };
        // main symbols and I/O boxes, not contacts, terminals or sub-parts
        if !(symbol.role == kxmodel::Role::Main || symbol.is_channel()) || symbol.is_terminal() || symbol.is_core() {
            continue;
        }
        let lib_name = symbol.name.as_str();
        let Some(t) = templates.iter().find(|t| t.matches(symbol)) else { continue };
        let mut vals = values_of(sym);
        if symbol.is_channel() {
            let tok = chan.tokens.get(&sym).cloned().flatten().unwrap_or_default();
            vals.insert("datenpunkt".into(), tok);
            if let Some(d) = chan.wired.get(&sym) {
                for (k, v) in values_of(*d) {
                    vals.insert(format!("geraet.{k}"), v);
                }
            }
        }
        let (page, sobj, at) = symb[&sym];
        for lf in &t.fields {
            if !FIELDS.iter().any(|f| f.0 == lf.field) {
                continue;
            }
            let rendered = render(&lf.text, &vals);
            // the template fields are named as in EWF (`sTx2`)
            let want = kxewf::model::field_from_kind(&lf.field);
            let Some((fp, fo, text)) = st.of(sym).iter().find(|f| Some(&f.field) == want.as_ref()).map(|f| (f.page, f.obj, f.text.clone())) else {
                let sign = devs.placement(sym).map(|p| p.symbol.clone()).unwrap_or_default();
                let e = nofield.entry((t.name.clone(), lib_name.to_string(), lf.field.clone())).or_insert((0, page, vec![sobj], at, sign));
                e.0 += 1;
                continue;
            };
            report.values.insert((sym, lf.field.clone()), LabelValue { page: fp, obj: fo, text: text.clone(), rendered: rendered.clone() });
            if !rendered.is_empty() && text.trim() != rendered {
                let fname = FIELDS.iter().find(|f| f.0 == lf.field).map(|f| f.1).unwrap_or("");
                let who = vals.get("bmk").filter(|b| !b.is_empty()).cloned().unwrap_or_else(|| lib_name.to_string());
                let now = if text.trim().is_empty() { "leer".to_string() } else { format!("„{}“", text.trim()) };
                report.findings.push(LabelFinding {
                    kind: LabelKind::Differs,
                    page,
                    objs: vec![sobj, fo],
                    at,
                    text: format!("{who}: {fname} ist {now}, Vorlage „{}“ ergibt „{rendered}“", t.name),
                    fix: Some((format!("{fname} auf „{rendered}“ setzen"), vec![TextFix { page: fp, obj: fo, text: rendered }])),
                    current: text.trim().to_string(),
                    symbol: String::new(),
                });
            }
        }
    }
    for ((tname, lib, field), (n, page, objs, at, symbol)) in nofield {
        let fname = FIELDS.iter().find(|f| f.0 == field).map(|f| f.1).unwrap_or(&field);
        let times = if n > 1 { format!(" ({n}×)") } else { String::new() };
        report.findings.push(LabelFinding {
            kind: LabelKind::NoField,
            page,
            objs,
            at,
            text: format!("Symbol „{lib}“ hat kein Feld {fname} für Vorlage „{tname}“{times}"),
            fix: None,
            current: String::new(),
            symbol,
        });
    }
    report
}

/// "TF21 Vorlauffühler" → ("TF21", "Vorlauffühler"); a title without code is all name.
fn split_title(t: &str) -> (String, String) {
    let t = t.trim();
    let mut it = t.splitn(2, char::is_whitespace);
    let first = it.next().unwrap_or("");
    let letters = first.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    let is_code = letters > 0 && letters < first.len() && first[letters..].chars().all(|c| c.is_ascii_digit());
    if is_code {
        (first.to_string(), it.next().unwrap_or("").trim().to_string())
    } else {
        (String::new(), t.to_string())
    }
}

/// State after the last processed edit, for letting generated texts follow (like `ChanBaseline`).
#[derive(Clone, Debug, Default)]
pub struct LabelBaseline {
    values: HashMap<(kxmodel::PlacementId, String), LabelValue>,
    syms: HashSet<kxmodel::PlacementId>,
    /// texts typed over a template per field (a copy of such a device keeps it)
    typed: HashMap<String, HashSet<String>>,
}

impl LabelBaseline {
    pub fn new(r: &LabelReport) -> LabelBaseline {
        let mut typed: HashMap<String, HashSet<String>> = HashMap::new();
        for ((_, f), v) in &r.values {
            if !v.rendered.is_empty() && !v.text.trim().is_empty() && v.text.trim() != v.rendered {
                typed.entry(f.clone()).or_default().insert(v.text.trim().to_string());
            }
        }
        LabelBaseline { values: r.values.clone(), syms: r.values.keys().map(|k| k.0).collect(), typed }
    }

    /// Text changes to make automatically after an edit:
    /// * a field that showed the generated text and was not typed over follows a new value;
    /// * a new symbol (placed or copied) gets its texts: the field holds the library's sample text
    ///   or the generated text of the original. Only a text someone typed over a template elsewhere
    ///   (a copy of such a device) is kept.
    pub fn auto(&self, r: &LabelReport) -> Vec<TextFix> {
        let mut out = Vec::new();
        let mut keys: Vec<&(kxmodel::PlacementId, String)> = r.values.keys().collect();
        keys.sort();
        for k in keys {
            let v = &r.values[k];
            if v.rendered.is_empty() || v.text.trim() == v.rendered {
                continue;
            }
            let follow = match self.values.get(k) {
                Some(old) => old.text.trim() == old.rendered && v.text == old.text,
                None if !self.syms.contains(&k.0) => !self.typed.get(&k.1).is_some_and(|t| t.contains(v.text.trim())),
                None => false,
            };
            if follow {
                out.push(TextFix { page: v.page, obj: v.obj, text: v.rendered.clone() });
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "labels_tests.rs"]
mod sheet_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_and_splits() {
        let mut v = HashMap::new();
        v.insert("aggregat.name".to_string(), "Vorlauffühler".to_string());
        v.insert("aks".to_string(), "L01.TF21".to_string());
        assert_eq!(render("{aggregat.name}  ({AKS})", &v), "Vorlauffühler (L01.TF21)");
        assert_eq!(render("{artikel.bezeichnung}", &v), "");
        assert_eq!(render("Fühler {unbekannt} Nord", &v), "Fühler Nord");
        assert_eq!(split_title("TF21 Vorlauffühler"), ("TF21".into(), "Vorlauffühler".into()));
        assert_eq!(split_title("Steuersicherung"), ("".into(), "Steuersicherung".into()));
        let t = &starter_templates()[0];
        let symbol = |role, class, family: &str, name: &str| kxmodel::PlacementFacts { role, class, family: kxmodel::Family::new(family), name: name.into(), ..Default::default() };
        let (main, linked) = (kxmodel::Role::Main, kxmodel::Role::Linked);
        let sensor = kxmodel::Class::Field(kxmodel::FieldKind::Sensor);
        assert!(t.matches(&symbol(main, sensor, "Ger_R", "Fühler NTC")));
        assert!(t.matches(&symbol(main, sensor, "Ger_B", "Temperaturschalter")));
        assert!(!t.matches(&symbol(main, kxmodel::Class::Coil, "Kon_K", "Schliesser")));
        assert!(starter_templates()[2].matches(&symbol(linked, kxmodel::Class::PlcModule, "Mod_000", "SPS-Input/Output mit Text")));
    }
}
