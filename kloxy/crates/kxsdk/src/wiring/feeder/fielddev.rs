//! Field devices of the libraries: finding a device by name or role and resolving the symbol files of a field feeder.

use crate::geom::P;
use kxewf::library::SymbolFile;

/// Own company libraries («Firma …», e.g. Firma Elektro): their terminals, cables and devices of the same name win.
fn is_company(p: &std::path::Path) -> bool {
    crate::symbols::libs::key_of(p).starts_with("firma")
}

/// Field devices of the libraries: device (kind `MGer_M/B/Y`), at least two pins, all in one row.
/// Sorted by name; a name in several libraries takes the one of the company library.
pub fn field_devices(index: &[crate::tools::SymInfo]) -> Vec<&crate::tools::SymInfo> {
    let ok = |s: &&crate::tools::SymInfo| {
        let k = s.kind.trim();
        // M motors, B sensors and switches, Y valves and actuators; of R only the resistance thermometers (PT100, NTC), no resistors
        let rtd = k.starts_with("MGer_R") && s.name.to_lowercase().contains("fühler");
        s.device && (k.starts_with("MGer_M") || k.starts_with("MGer_B") || k.starts_with("MGer_Y") || rtd) && s.pins.len() >= 2 && s.pins.iter().all(|p| (p.1[1] - s.pins[0].1[1]).abs() < 0.01)
    };
    let mut v: Vec<&crate::tools::SymInfo> = index.iter().filter(ok).collect();
    // by name, own first on the same name (dedup keeps the first)
    v.sort_by(|a, b| a.name.cmp(&b.name).then(is_company(&b.path).cmp(&is_company(&a.path))));
    v.dedup_by(|a, b| a.name == b.name);
    v
}

/// The roles a word for a field device can mean, as the kind letter (`MGer_Y`: valves and actuators,
/// `MGer_M`: motors, `MGer_R`/`MGer_B`: sensors, `MGer_B`: switches and monitors). Valve before motor, because
/// "Stellantrieb" means a valve.
const ROLE_WORDS: [(&[&str], &[char]); 4] = [
    (&["ventil", "klappe", "antrieb", "stellglied", "schieber", "magnet"], &['Y']),
    (&["pumpe", "motor", "ventilator", "lüfter", "luefter", "gebläse", "geblaese", "verdichter"], &['M']),
    (&["fühler", "fuehler", "sensor", "temperatur", "feuchte", "pt100", "ni1000", "ntc"], &['R', 'B']),
    (&["thermostat", "pressostat", "wächter", "waechter", "schalter", "melder", "schwimmer"], &['B']),
];

/// Field device for a wish whose name does not match: by the role the word means ("Stellventil" → the valve of
/// the library, "Umwälzpumpe" → a motor). Among the devices of the role the one with the most shared words, else
/// the first. `devs`: name and kind (`MGer_Y` …).
pub fn by_role<'a>(devs: &[(&'a str, &str)], want: &str) -> Option<&'a str> {
    let w = want.to_lowercase();
    let letters = ROLE_WORDS.iter().find(|(words, _)| words.iter().any(|x| w.contains(x))).map(|(_, l)| *l)?;
    let letter = |kind: &str| kind.trim().strip_prefix("MGer_").and_then(|r| r.chars().next());
    let words: Vec<&str> = w.split(|c: char| !c.is_alphanumeric()).filter(|x| x.chars().count() >= 3).collect();
    let shared = |name: &str| {
        let n = name.to_lowercase();
        words.iter().filter(|x| n.contains(**x)).count() + n.split(|c: char| !c.is_alphanumeric()).filter(|x| x.chars().count() >= 3 && w.contains(x)).count()
    };
    // the order of the roles counts (PT100 before a general sensor), then the shared words, then the name
    letters.iter().find_map(|l| {
        let mut of: Vec<&(&'a str, &str)> = devs.iter().filter(|(_, k)| letter(k) == Some(*l)).collect();
        of.sort_by_key(|(n, _)| std::cmp::Reverse(shared(n)));
        of.first().map(|(n, _)| *n)
    })
}

/// Symbol files of a field feeder.
#[derive(Clone, Debug)]
pub struct FieldPaths {
    pub device: std::path::PathBuf,
    /// name of the device in the library
    pub name: String,
    /// pins of the device relative to the insertion point
    pub pins: Vec<(String, P)>,
    pub term_first: std::path::PathBuf,
    pub term_next: std::path::PathBuf,
    pub term_pe: Option<std::path::PathBuf>,
    pub term_n: Option<std::path::PathBuf>,
    pub cab_first: std::path::PathBuf,
    pub cab_next: std::path::PathBuf,
}

/// Finds device, terminals and cable in the libraries. The device by name (company library first); terminals and
/// cable cores by the roles of the company standard (`chosen`, [`crate::symbols::roles`]), so the same as the
/// terminal tool, power rails and templates.
pub fn resolve(index: &[crate::tools::SymInfo], chosen: &std::collections::BTreeMap<String, String>, device: &str) -> Result<FieldPaths, String> {
    let mut devs = field_devices(index);
    // own devices first (same name in several libraries)
    devs.sort_by_key(|s| !is_company(&s.path));
    let want = device.trim().to_lowercase();
    let d = devs
        .iter()
        .find(|s| s.name.trim().to_lowercase() == want)
        .or_else(|| devs.iter().find(|s| s.name.to_lowercase().contains(&want)))
        .or_else(|| {
            let pairs: Vec<(&str, &str)> = devs.iter().map(|s| (s.name.as_str(), s.kind.as_str())).collect();
            by_role(&pairs, &want).and_then(|n| devs.iter().find(|s| s.name == n))
        })
        .ok_or_else(|| format!("Feldgerät '{device}' gibt es nicht. Verfügbar: {}", devs.iter().map(|s| s.name.trim()).collect::<Vec<_>>().join(", ")))?;
    let role = |key: &str| crate::symbols::roles::resolve(index, chosen, key);
    let tf = role("klemme.erste").ok_or("Kein Klemmensymbol (MKle_X) in der Bibliothek.")?;
    let tn = role("klemme.folgende").unwrap_or(tf);
    let cf = role("leiter.erste").ok_or("Kein Kabelsymbol (MKab_W) in der Bibliothek.")?;
    let cn = role("leiter.folgende").ok_or("Kein Kabelsymbol (mKab_W) in der Bibliothek.")?;
    Ok(FieldPaths {
        device: d.path.clone(),
        name: d.name.trim().to_string(),
        pins: d.pins.clone(),
        term_first: tf.path.clone(),
        term_next: tn.path.clone(),
        term_pe: role("klemme.pe").map(|s| s.path.clone()),
        term_n: role("klemme.n").map(|s| s.path.clone()),
        cab_first: cf.path.clone(),
        cab_next: cn.path.clone(),
    })
}

/// The loaded symbols of a field feeder.
pub struct FieldSyms<'a> {
    pub device: &'a SymbolFile,
    pub term_first: &'a SymbolFile,
    pub term_next: &'a SymbolFile,
    pub term_pe: Option<&'a SymbolFile>,
    pub term_n: Option<&'a SymbolFile>,
    pub cab_first: &'a SymbolFile,
    pub cab_next: &'a SymbolFile,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_is_found_by_its_role() {
        let devs = [("Drehstrommotor", "MGer_M"), ("Fühler", "MGer_B"), ("Fühler PT100", "MGer_R"), ("Magnetventil ext.", "MGer_Y"), ("Thermostat extern", "MGer_B")];
        assert_eq!(by_role(&devs, "Stellventil"), Some("Magnetventil ext."));
        assert_eq!(by_role(&devs, "Stellantrieb 0-10 V"), Some("Magnetventil ext."), "Antrieb ist ein Ventil, kein Motor");
        assert_eq!(by_role(&devs, "Umwälzpumpe"), Some("Drehstrommotor"));
        assert_eq!(by_role(&devs, "Vorlauftemperatur PT100"), Some("Fühler PT100"), "Messwiderstand vor allgemeinem Fühler");
        assert_eq!(by_role(&devs, "Frostschutzthermostat"), Some("Thermostat extern"));
        assert_eq!(by_role(&devs, "Kaffeemaschine"), None);
        assert_eq!(by_role(&[("Drehstrommotor", "MGer_M")], "Stellventil"), None, "ohne Ventil in der Bibliothek kein Ersatz");
    }
}
