//! Label templates ("Beschriftungsvorlagen", plan `docs/cad-kern-plan.md` E/C3): per kind of symbol,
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

use kxmodel::Field;
use msformat::library::Article;
use msformat::model::Sym;
use msformat::session::chantext::TextFix;
use msformat::session::chantext::{is_channel_kind, ChanReport};
use msformat::session::nets::Potentials;
use msformat::session::Session;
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
    fn matches(&self, kind: &str, lib_name: &str) -> bool {
        let letter = kind.rsplit('_').next().unwrap_or("");
        let name = lib_name.to_lowercase();
        self.applies.iter().map(|a| a.trim()).filter(|a| !a.is_empty()).any(|a| {
            if let Some(l) = a.strip_prefix('=') {
                kind.starts_with('M') && letter.eq_ignore_ascii_case(l.trim())
            } else if a.eq_ignore_ascii_case("kanal") {
                is_channel_kind(kind)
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
    pub values: HashMap<(i64, String), LabelValue>,
}

/// Replaces `{key}` by `vals[key]` (missing: empty), tidies spaces.
/// Verweistext nach IEC 61082 aus Lagen („12.3“): `/12.3`, mehrere `/12.3, /14.1`, ab dem dritten `/12.3, /14.1 …`.
/// Nur ASCII, damit das PDF (WinAnsi) ihn ohne Ersatzzeichen druckt. Leer ohne Lage.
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

/// Checks all templated fields.
pub fn label_report(s: &Session, pot: &Potentials, chan: &ChanReport, templates: &[LabelTemplate], articles: &[Article]) -> LabelReport {
    label_report_with(s, pot, chan, templates, articles, &|_| String::new())
}

/// [`label_report`] with the reference to the principle diagram: `prinzip` gives the text for an AKS
/// (`Prinzip 70.3`, empty if the aggregate is not drawn in a principle diagram).
pub fn label_report_with(s: &Session, pot: &Potentials, chan: &ChanReport, templates: &[LabelTemplate], articles: &[Article], prinzip: &dyn Fn(&str) -> String) -> LabelReport {
    // text fields and boxes of every symbol
    let mut fields: HashMap<i64, Vec<(Field, i64, kxmodel::ElementId, String)>> = HashMap::new();
    let mut symb: HashMap<i64, (i64, kxmodel::ElementId, Option<[f64; 2]>)> = HashMap::new();
    for (num, _) in s.page_list() {
        let Some(m) = s.model(num) else { continue };
        for d in &m.devices {
            if let Some(sym) = d.placement.map(|x| x.sym()).filter(|x| *x > 0) {
                symb.entry(sym).or_insert((num, d.symbol, Some(d.at)));
            }
        }
        for t in m.dev_texts() {
            if let Some(sym) = t.placement.map(|x| x.sym()).filter(|x| *x > 0) {
                fields.entry(sym).or_default().push((t.field.clone(), num, t.id, t.text.clone()));
            }
        }
    }
    // je Blatt einmal: Einstellungen (Anlage, Ort) und Funktionstitel; pro Symbol wäre das quadratisch
    let page_nums: std::collections::BTreeSet<i64> = symb.values().map(|x| x.0).collect();
    let page_info: HashMap<i64, (msformat::session::PageSettings, Vec<msformat::session::structure::PageFunction>)> =
        page_nums.into_iter().map(|n| (n, (s.page_settings(n).unwrap_or_default(), s.page_functions(n)))).collect();
    let field_text = |sym: i64, field: &Field| fields.get(&sym).and_then(|v| v.iter().find(|f| f.0 == *field)).map(|f| f.3.clone()).unwrap_or_default();
    let by_typ: HashMap<String, &Article> = articles.iter().map(|a| (a.typ.trim().to_lowercase(), a)).collect();
    let values_of = |sym: i64| -> HashMap<String, String> {
        let mut v: HashMap<String, String> = HashMap::new();
        let page = symb.get(&sym).map(|x| x.0).unwrap_or(0);
        let aks_here = chan.devices.get(&sym).cloned().unwrap_or_default();
        v.insert("verweis.prinzip".into(), if aks_here.is_empty() { String::new() } else { prinzip(&aks_here) });
        v.insert("aks".into(), aks_here);
        let bmk = s.tag_of_sym(sym, page);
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
        let empty = (msformat::session::PageSettings::default(), Vec::new());
        let (ps, fns) = page_info.get(&page).unwrap_or(&empty);
        v.insert("anlage".into(), ps.anl.trim().trim_matches('-').to_string());
        v.insert("ort".into(), ps.ort.trim().trim_matches('-').to_string());
        let lage = s.project().and_then(|p| p.sym(sym)).and_then(|r| r.get_str("lage")).map(|l| l.trim().to_string()).unwrap_or_default();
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
    let mut syms: Vec<i64> = symb.keys().copied().collect();
    syms.sort();
    for sym in syms {
        let kind = pot.kinds.get(&sym).map(|k| k.as_str()).unwrap_or("");
        // main symbols and I/O boxes, not contacts, terminals or sub-parts
        if !(kind.starts_with('M') || is_channel_kind(kind)) || kind.contains("Kle") || kind.contains("Kab") {
            continue;
        }
        let lib_name = pot.sym_names.get(&sym).map(|n| n.as_str()).unwrap_or("");
        let Some(t) = templates.iter().find(|t| t.matches(kind, lib_name)) else { continue };
        let mut vals = values_of(sym);
        if is_channel_kind(kind) {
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
            // die Felder der Vorlagen heissen wie in EWF (`sTx2`)
            let want = msformat::model::field_from_kind(&lf.field);
            let Some((_, fp, fo, text)) = fields.get(&sym).and_then(|v| v.iter().find(|f| Some(&f.0) == want.as_ref())).cloned() else {
                let sign = s.project().and_then(|p| p.sym(sym)).and_then(|r| r.get_str("sign")).map(|v| v.trim().to_string()).unwrap_or_default();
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
    values: HashMap<(i64, String), LabelValue>,
    syms: HashSet<i64>,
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
        let mut keys: Vec<&(i64, String)> = r.values.keys().collect();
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
        assert!(t.matches("MGer_R", "Fühler NTC"));
        assert!(t.matches("MGer_B", "Temperaturschalter"));
        assert!(!t.matches("MKon_K", "Schliesser"));
        assert!(starter_templates()[2].matches("lMod_000", "SPS-Input/Output mit Text"));
    }
}
