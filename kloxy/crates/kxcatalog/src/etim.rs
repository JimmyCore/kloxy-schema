//! ETIM data of manufacturers (BMEcat) and what the company makes of it (plan C2).
//!
//! A manufacturer sends articles with an ETIM class (`EC000123`) and features (`EF000456` with a
//! value). Which feature means what for the schematic (signal, supply, power, range, a parameter of
//! the aggregate type) differs between classes and ETIM versions, so the assignment is data of the
//! company, kept in `Katalog/etim-zuordnung.json` and edited in the program; nothing is built in.
//!
//! * [`parse_bmecat`] reads BMEcat 1.2 (`ARTICLE`, `ARTICLE_FEATURES`) and 2005 (`PRODUCT`,
//!   `PRODUCT_FEATURES`), only the features of an ETIM feature system.
//! * [`EtimMap::fill`] turns the features of a product into the connection picture and parameters.

use crate::model::{Connection, EtimFeature, Product};
use roxmltree::{Document, Node};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// One article of a BMEcat file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EtimArticle {
    pub gtin: String,
    pub order_number: String,
    /// `SUPPLIER_PID` / `SUPPLIER_AID`
    pub pid: String,
    pub maker: String,
    /// type designation of the maker (`MANUFACTURER_TYPE_DESCR`, else the article number)
    pub typ: String,
    pub name: String,
    /// `EC000123`, empty if the article has no ETIM class
    pub class: String,
    /// `ETIM-7.0`
    pub system: String,
    pub features: Vec<EtimFeature>,
    /// first price of the article (`PRICE_AMOUNT`), if the file has prices
    pub price: Option<f64>,
}

fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == name)
}

fn text_of(n: Option<Node>) -> String {
    n.and_then(|n| n.text()).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// Reads the articles of a BMEcat file. Articles without features are kept (class empty).
pub fn parse_bmecat(xml: &str) -> Result<Vec<EtimArticle>, String> {
    let xml = xml.trim_start_matches('\u{feff}');
    let doc = Document::parse(xml).map_err(|e| format!("Keine lesbare XML-Datei: {e}"))?;
    let root = doc.root_element();
    if !root.tag_name().name().eq_ignore_ascii_case("BMECAT") {
        return Err("Das ist keine BMEcat-Datei (Wurzelelement BMECAT fehlt).".into());
    }
    let supplier = root.descendants().find(|n| n.is_element() && n.tag_name().name() == "SUPPLIER_NAME").map(|n| text_of(Some(n))).unwrap_or_default();
    let mut out = Vec::new();
    for n in root.descendants().filter(|n| n.is_element() && matches!(n.tag_name().name(), "PRODUCT" | "ARTICLE")) {
        let pid = text_of(child(n, "SUPPLIER_PID").or_else(|| child(n, "SUPPLIER_AID")));
        if pid.is_empty() {
            continue;
        }
        let details = child(n, "PRODUCT_DETAILS").or_else(|| child(n, "ARTICLE_DETAILS"));
        let get = |name: &str| text_of(details.and_then(|d| child(d, name)));
        let typ = [get("MANUFACTURER_TYPE_DESCR"), get("MANUFACTURER_AID")].into_iter().find(|s| !s.is_empty()).unwrap_or_else(|| pid.clone());
        let maker = [get("MANUFACTURER_NAME"), supplier.clone()].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
        let price = n.descendants().find(|c| c.is_element() && c.tag_name().name() == "PRICE_AMOUNT").and_then(|c| crate::import::parse_number(&text_of(Some(c))));
        let gtin = details
            .and_then(|d| d.children().find(|v| v.is_element() && v.tag_name().name() == "INTERNATIONAL_PID" && matches!(v.attribute("type"), Some("gtin" | "ean"))))
            .map(|v| text_of(Some(v)))
            .unwrap_or_else(|| get("EAN"));
        let mut a = EtimArticle { gtin, order_number: get("MANUFACTURER_AID"), pid, maker, typ, name: get("DESCRIPTION_SHORT"), price, ..Default::default() };
        for cont in n.children().filter(|c| c.is_element() && matches!(c.tag_name().name(), "PRODUCT_FEATURES" | "ARTICLE_FEATURES")) {
            let system = text_of(child(cont, "REFERENCE_FEATURE_SYSTEM_NAME"));
            if !system.to_ascii_uppercase().starts_with("ETIM") {
                continue;
            }
            a.system = system;
            // the class: on the container, or on a feature group inside it
            let class = text_of(child(cont, "REFERENCE_FEATURE_GROUP_ID"));
            if !class.is_empty() {
                a.class = class;
            }
            for f in cont.descendants().filter(|c| c.is_element() && c.tag_name().name() == "FEATURE") {
                let id = text_of(child(f, "FNAME"));
                let values: Vec<String> = f.children().filter(|c| c.is_element() && c.tag_name().name() == "FVALUE").map(|v| text_of(Some(v))).filter(|v| !v.is_empty()).collect();
                if id.is_empty() || values.is_empty() {
                    continue;
                }
                a.features.push(EtimFeature { id, value: values.join(", "), unit: text_of(child(f, "FUNIT")) });
            }
        }
        out.push(a);
    }
    if out.is_empty() {
        return Err("Die Datei enthält keine Artikel (PRODUCT oder ARTICLE mit SUPPLIER_PID).".into());
    }
    Ok(out)
}

/// The unit as people write it: BMEcat gives UN/ECE codes (`CEL`, `VLT`). Unknown codes stay as they are.
pub fn unit_text(code: &str) -> String {
    let c = code.trim();
    match c.to_ascii_uppercase().as_str() {
        "CEL" => "°C",
        "FAH" => "°F",
        "KEL" => "K",
        "VLT" => "V",
        "MVL" => "mV",
        "AMP" => "A",
        "MAM" => "mA",
        "WTT" => "W",
        "KWT" => "kW",
        "KVA" => "kVA",
        "HTZ" => "Hz",
        "OHM" => "Ω",
        "KOH" => "kΩ",
        "MTR" => "m",
        "MMT" => "mm",
        "CMT" => "cm",
        "BAR" => "bar",
        "PAL" => "Pa",
        "KPA" => "kPa",
        "MPA" => "MPa",
        "LTR" => "l",
        "P1" => "%",
        "SEC" => "s",
        "MIN" => "min",
        "HUR" => "h",
        "KGM" => "kg",
        _ => return c.to_string(),
    }
    .to_string()
}

/// What a feature fills.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Signal,
    Supply,
    /// power in VA (a number)
    Va,
    /// measuring range: the lower and the upper limit come from two features
    RangeMin,
    RangeMax,
    /// a technical datum of the aggregate type (`power_kw`)
    Param(String),
}

impl Target {
    /// `signal`, `supply`, `va`, `range_min`, `range_max`, `param:power_kw`.
    pub fn key(&self) -> String {
        match self {
            Target::Signal => "signal".into(),
            Target::Supply => "supply".into(),
            Target::Va => "va".into(),
            Target::RangeMin => "range_min".into(),
            Target::RangeMax => "range_max".into(),
            Target::Param(k) => format!("param:{k}"),
        }
    }

    pub fn parse(s: &str) -> Option<Target> {
        let s = s.trim();
        Some(match s {
            "signal" => Target::Signal,
            "supply" => Target::Supply,
            "va" => Target::Va,
            "range_min" => Target::RangeMin,
            "range_max" => Target::RangeMax,
            _ => Target::Param(s.strip_prefix("param:").filter(|k| !k.trim().is_empty())?.trim().to_string()),
        })
    }

    /// Name for the editor.
    pub fn label(&self) -> String {
        match self {
            Target::Signal => "Signal".into(),
            Target::Supply => "Speisung".into(),
            Target::Va => "Leistung VA".into(),
            Target::RangeMin => "Messbereich von".into(),
            Target::RangeMax => "Messbereich bis".into(),
            Target::Param(k) => format!("Datum {k}"),
        }
    }
}

/// One rule: this feature (of this class) fills that field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// `EC…`; empty: any class
    #[serde(default)]
    pub class: String,
    /// `EF000123`
    pub feature: String,
    /// see [`Target::key`]
    pub target: String,
    /// value codes or values to the text the company wants (`EV000852` → `Pt1000`)
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    /// write the unit behind the value (`24 V`)
    #[serde(default)]
    pub with_unit: bool,
}

/// The company's assignment of ETIM features.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EtimMap {
    #[serde(default)]
    pub rules: Vec<Rule>,
}

/// What [`EtimMap::fill`] found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filled {
    pub connection: Connection,
    pub params: BTreeMap<String, String>,
    /// ids of the features that a rule used
    pub used: Vec<String>,
}

const FILE: &str = "etim-zuordnung.json";

impl EtimMap {
    /// Reads `<catalog>/etim-zuordnung.json`; no file is an empty assignment.
    pub fn load(dir: &Path) -> EtimMap {
        std::fs::read_to_string(dir.join(FILE)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    /// Saves through a temporary file, so that a reader never sees half a file.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, json).map_err(|e| format!("Zuordnung nicht speicherbar: {e}"))?;
        std::fs::rename(&tmp, dir.join(FILE)).map_err(|e| format!("Zuordnung nicht speicherbar: {e}"))
    }

    /// The rule for a feature of a class: the one of the class before the general one.
    pub fn rule_for(&self, class: &str, feature: &str) -> Option<&Rule> {
        let f = feature.trim();
        self.rules
            .iter()
            .find(|r| r.feature.trim() == f && !r.class.trim().is_empty() && r.class.trim() == class.trim())
            .or_else(|| self.rules.iter().find(|r| r.feature.trim() == f && r.class.trim().is_empty()))
    }

    /// The connection picture and parameters that the features of an article give.
    pub fn fill(&self, class: &str, features: &[EtimFeature]) -> Filled {
        let mut out = Filled::default();
        let (mut lo, mut hi) = (None::<String>, None::<String>);
        for f in features {
            let Some(rule) = self.rule_for(class, &f.id) else { continue };
            let Some(target) = Target::parse(&rule.target) else { continue };
            let raw = f.value.trim();
            let mut v = rule.values.get(raw).cloned().unwrap_or_else(|| raw.to_string());
            if rule.with_unit && !f.unit.trim().is_empty() && !rule.values.contains_key(raw) {
                v = format!("{v} {}", unit_text(&f.unit));
            }
            match target {
                Target::Signal => out.connection.signal = v,
                Target::Supply => out.connection.supply = v,
                Target::Va => out.connection.va = crate::import::parse_number(&v),
                Target::RangeMin => lo = Some(v),
                Target::RangeMax => hi = Some(v),
                Target::Param(k) => {
                    out.params.insert(k, v);
                }
            }
            out.used.push(f.id.clone());
        }
        match (lo, hi) {
            (Some(a), Some(b)) => out.connection.range = format!("{a}…{b}"),
            (Some(a), None) => out.connection.range = format!("ab {a}"),
            (None, Some(b)) => out.connection.range = format!("bis {b}"),
            (None, None) => {}
        }
        out
    }
}

impl Product {
    /// Fills what is still empty from the ETIM features of the product. Returns how many fields
    /// were filled; what the person typed is kept.
    pub fn fill_from_etim(&mut self, map: &EtimMap) -> usize {
        let class = self.etim.clone();
        let f = map.fill(&class, &self.features);
        let mut n = 0;
        let mut c = self.connection.take().unwrap_or_default();
        if c.signal.is_empty() && !f.connection.signal.is_empty() {
            c.signal = f.connection.signal;
            n += 1;
        }
        if c.supply.is_empty() && !f.connection.supply.is_empty() {
            c.supply = f.connection.supply;
            n += 1;
        }
        if c.va.is_none() && f.connection.va.is_some() {
            c.va = f.connection.va;
            n += 1;
        }
        if c.range.is_empty() && !f.connection.range.is_empty() {
            c.range = f.connection.range;
            n += 1;
        }
        self.connection = (!c.is_empty()).then_some(c);
        for (k, v) in f.params {
            if self.data.get(&k).is_none_or(|x| x.trim().is_empty()) {
                self.data.insert(k, v);
                n += 1;
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Meta;

    const BME2005: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<BMECAT version="2005" xmlns="http://www.bmecat.org/bmecat/2005">
  <HEADER><CATALOG><LANGUAGE>deu</LANGUAGE></CATALOG><SUPPLIER><SUPPLIER_NAME>Siemens Schweiz</SUPPLIER_NAME></SUPPLIER></HEADER>
  <T_NEW_CATALOG>
    <PRODUCT>
      <SUPPLIER_PID>BPZ:QAE2120.010</SUPPLIER_PID>
      <PRODUCT_DETAILS>
        <DESCRIPTION_SHORT>Anlegefühler Pt1000</DESCRIPTION_SHORT>
        <MANUFACTURER_TYPE_DESCR>QAE2120.010</MANUFACTURER_TYPE_DESCR>
        <MANUFACTURER_NAME>Siemens</MANUFACTURER_NAME>
      </PRODUCT_DETAILS>
      <PRODUCT_FEATURES>
        <REFERENCE_FEATURE_SYSTEM_NAME>ETIM-7.0</REFERENCE_FEATURE_SYSTEM_NAME>
        <REFERENCE_FEATURE_GROUP_ID>EC001234</REFERENCE_FEATURE_GROUP_ID>
        <FEATURE><FNAME>EF000100</FNAME><FVALUE>EV000852</FVALUE></FEATURE>
        <FEATURE><FNAME>EF000200</FNAME><FVALUE>-50</FVALUE><FUNIT>CEL</FUNIT></FEATURE>
        <FEATURE><FNAME>EF000201</FNAME><FVALUE>150</FVALUE><FUNIT>CEL</FUNIT></FEATURE>
        <FEATURE><FNAME>EF000300</FNAME><FVALUE>24</FVALUE><FUNIT>V</FUNIT></FEATURE>
        <FEATURE><FNAME>EF000400</FNAME></FEATURE>
      </PRODUCT_FEATURES>
      <PRODUCT_FEATURES>
        <REFERENCE_FEATURE_SYSTEM_NAME>ECLASS-11.0</REFERENCE_FEATURE_SYSTEM_NAME>
        <REFERENCE_FEATURE_GROUP_ID>27-20-01-01</REFERENCE_FEATURE_GROUP_ID>
        <FEATURE><FNAME>AAA001</FNAME><FVALUE>nicht ETIM</FVALUE></FEATURE>
      </PRODUCT_FEATURES>
    </PRODUCT>
    <PRODUCT>
      <SUPPLIER_PID>X-2</SUPPLIER_PID>
    </PRODUCT>
    <PRODUCT><PRODUCT_DETAILS/></PRODUCT>
  </T_NEW_CATALOG>
</BMECAT>"#;

    const BME12: &str = r#"<BMECAT version="1.2"><HEADER><SUPPLIER><SUPPLIER_NAME>Belimo</SUPPLIER_NAME></SUPPLIER></HEADER>
<T_NEW_CATALOG><ARTICLE><SUPPLIER_AID>01DT-1BH</SUPPLIER_AID>
<ARTICLE_DETAILS><DESCRIPTION_SHORT>Kanalfühler</DESCRIPTION_SHORT></ARTICLE_DETAILS>
<ARTICLE_FEATURES><REFERENCE_FEATURE_SYSTEM_NAME>ETIM-4.0</REFERENCE_FEATURE_SYSTEM_NAME><REFERENCE_FEATURE_GROUP_ID>EC000240</REFERENCE_FEATURE_GROUP_ID>
<FEATURE><FNAME>EF000010</FNAME><FVALUE>a</FVALUE><FVALUE>b</FVALUE></FEATURE></ARTICLE_FEATURES>
</ARTICLE></T_NEW_CATALOG></BMECAT>"#;

    fn map() -> EtimMap {
        let mut values = BTreeMap::new();
        values.insert("EV000852".to_string(), "Pt1000".to_string());
        EtimMap {
            rules: vec![
                Rule { class: String::new(), feature: "EF000100".into(), target: "signal".into(), values, with_unit: false },
                Rule { class: "EC001234".into(), feature: "EF000200".into(), target: "range_min".into(), values: BTreeMap::new(), with_unit: true },
                Rule { class: "EC001234".into(), feature: "EF000201".into(), target: "range_max".into(), values: BTreeMap::new(), with_unit: true },
                Rule { class: String::new(), feature: "EF000300".into(), target: "supply".into(), values: BTreeMap::new(), with_unit: true },
                Rule { class: String::new(), feature: "EF000500".into(), target: "param:power_kw".into(), values: BTreeMap::new(), with_unit: false },
            ],
        }
    }

    #[test]
    fn bmecat_2005_gives_class_features_and_only_etim() {
        let v = parse_bmecat(BME2005).unwrap();
        assert_eq!(v.len(), 2, "an element without SUPPLIER_PID is not an article");
        let a = &v[0];
        assert_eq!((a.pid.as_str(), a.maker.as_str(), a.typ.as_str(), a.name.as_str()), ("BPZ:QAE2120.010", "Siemens", "QAE2120.010", "Anlegefühler Pt1000"));
        assert_eq!((a.class.as_str(), a.system.as_str()), ("EC001234", "ETIM-7.0"));
        let ids: Vec<&str> = a.features.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["EF000100", "EF000200", "EF000201", "EF000300"], "no value, no feature; the ECLASS block is left out");
        assert_eq!(a.features[1], EtimFeature { id: "EF000200".into(), value: "-50".into(), unit: "CEL".into() });
        // no details: the supplier of the header and the article number
        assert_eq!((v[1].maker.as_str(), v[1].typ.as_str(), v[1].class.as_str()), ("Siemens Schweiz", "X-2", ""));
    }

    #[test]
    fn bmecat_12_and_errors() {
        let v = parse_bmecat(BME12).unwrap();
        assert_eq!((v[0].maker.as_str(), v[0].typ.as_str(), v[0].class.as_str()), ("Belimo", "01DT-1BH", "EC000240"));
        assert_eq!(v[0].features[0].value, "a, b", "several values stay together");
        assert!(parse_bmecat("<x/>").unwrap_err().contains("BMEcat"));
        assert!(parse_bmecat("<BMECAT><HEADER/></BMECAT>").unwrap_err().contains("keine Artikel"));
        assert!(parse_bmecat("kein xml <").unwrap_err().contains("XML"));
        let with_bom = format!("{}{}", char::from_u32(0xfeff).unwrap(), BME12);
        assert!(parse_bmecat(&with_bom).is_ok(), "a byte order mark is fine");
    }

    #[test]
    fn the_map_fills_connection_and_params_with_class_before_general() {
        let a = &parse_bmecat(BME2005).unwrap()[0];
        let f = map().fill(&a.class, &a.features);
        assert_eq!(f.connection.signal, "Pt1000", "a value code becomes the company's text");
        assert_eq!(f.connection.supply, "24 V", "unit behind the value");
        assert_eq!(f.connection.range, "-50 °C…150 °C", "UN/ECE codes become the usual signs");
        assert_eq!((unit_text("vlt").as_str(), unit_text("XYZ").as_str()), ("V", "XYZ"));
        assert_eq!(f.used.len(), 4);
        // a rule of another class does not apply
        let g = map().fill("EC999999", &a.features);
        assert_eq!(g.connection.range, "");
        assert_eq!(g.connection.signal, "Pt1000", "the general rule does");
        // the class rule wins over the general one
        let mut m = map();
        m.rules.push(Rule { class: "EC001234".into(), feature: "EF000100".into(), target: "param:art".into(), ..Default::default() });
        let h = m.fill(&a.class, &a.features);
        assert!(h.connection.signal.is_empty() && h.params.get("art").map(String::as_str) == Some("EV000852"), "{h:?}");
        assert_eq!(Target::parse("param:power_kw"), Some(Target::Param("power_kw".into())));
        assert_eq!(Target::parse("param:"), None);
        assert_eq!(Target::parse("quatsch"), None);
    }

    #[test]
    fn a_product_takes_only_what_is_still_empty_and_the_map_is_saved() {
        let a = &parse_bmecat(BME2005).unwrap()[0];
        let mut p = Product {
            meta: Meta::new("prod.siemens-qae2120"),
            maker: "Siemens".into(),
            typ: "QAE2120.010".into(),
            aggregate_type: "aggr.tf".into(),
            article_no: String::new(),
            supplier: String::new(),
            price: None,
            etim: a.class.clone(),
            datasheet: String::new(),
            data: BTreeMap::new(),
            connection: Some(Connection { supply: "230 V".into(), ..Default::default() }),
            features: a.features.clone(),
            ..Default::default()
        };
        assert_eq!(p.fill_from_etim(&map()), 2, "signal and range; the supply is typed and stays");
        let c = p.connection.clone().unwrap();
        assert_eq!((c.supply.as_str(), c.signal.as_str()), ("230 V", "Pt1000"));
        assert_eq!(p.fill_from_etim(&map()), 0, "the second time nothing is empty");
        let d = std::env::temp_dir().join(format!("sgpt_etim_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(EtimMap::load(&d).rules.is_empty(), "no file: empty");
        map().save(&d).unwrap();
        assert_eq!(EtimMap::load(&d), map());
        let _ = std::fs::remove_dir_all(&d);
    }
}
