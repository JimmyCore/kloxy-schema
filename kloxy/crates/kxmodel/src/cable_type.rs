//! Type data of a cable: its cores (number, colour, use), cross-section, shield and outer diameter. They come from the
//! article master; where it has none they are estimated from the type designation (`NYM-J 5x2,5`), and a cable takes
//! them without typing them ([`crate::Cable::typed`]).

use crate::{Cable, CableAttrs, Core, CoreColor, CoreUse, Known, Origin};

/// What a core is in its cable type.
#[derive(Clone, Debug, PartialEq)]
pub struct CoreType {
    /// number of the core in the cable (`1`, `2` …)
    pub name: String,
    pub color: Option<CoreColor>,
    pub usage: Option<CoreUse>,
}

/// The type data of a cable article.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CableType {
    pub cores: Vec<CoreType>,
    pub cross_section_mm2: Option<f64>,
    pub shielded: Option<bool>,
    pub outer_diameter_mm: Option<f64>,
}

/// Type data read from a designation: cores and cross-section, a protective earth core (`-J`, `G` between count and
/// cross-section) and a shield. The cores of up to five are coloured as HD 308 S2 gives it, more are numbered with a
/// green-yellow one last. `None` when the designation names no size.
pub fn from_designation(designation: &str) -> Option<CableType> {
    let (count, cross_section_mm2) = core_size(designation)?;
    let up = designation.to_uppercase();
    let protective = up.contains("-J") || has_g_between(&up);
    let shielded = Some(is_shielded(designation));
    let cores = count.map(|n| core_types(n, protective)).unwrap_or_default();
    Some(CableType { cores, cross_section_mm2, shielded, outer_diameter_mm: None })
}

/// `3G1,5`: a G right after the core count marks a green-yellow core.
fn has_g_between(up: &str) -> bool {
    let c: Vec<char> = up.chars().collect();
    c.windows(3).any(|w| w[0].is_ascii_digit() && w[1] == 'G' && w[2].is_ascii_digit())
}

/// The cores of a cable of `n` cores, with or without a protective earth core.
pub fn core_types(n: u32, protective: bool) -> Vec<CoreType> {
    use CoreColor::*;
    let colours: Option<&[CoreColor]> = match (n, protective) {
        (2, false) => Some(&[Blue, Brown]),
        (3, true) => Some(&[GreenYellow, Blue, Brown]),
        (3, false) => Some(&[Brown, Black, Grey]),
        (4, true) => Some(&[GreenYellow, Brown, Black, Grey]),
        (4, false) => Some(&[Blue, Brown, Black, Grey]),
        (5, true) => Some(&[GreenYellow, Blue, Brown, Black, Grey]),
        (5, false) => Some(&[Blue, Brown, Black, Grey, Black]),
        _ => None,
    };
    let core = |i: u32, color: Option<CoreColor>| CoreType { name: (i + 1).to_string(), color, usage: color.map(usage_of) };
    match colours {
        Some(c) => c.iter().enumerate().map(|(i, c)| core(i as u32, Some(*c))).collect(),
        // numbered black cores, the green-yellow one last
        None => (0..n).map(|i| core(i, if protective && i + 1 == n { Some(GreenYellow) } else { None })).collect(),
    }
}

/// The use a coloured core has in a power cable: green-yellow protective earth, blue neutral, the others phases.
fn usage_of(c: CoreColor) -> CoreUse {
    match c {
        CoreColor::GreenYellow => CoreUse::Protective,
        CoreColor::Blue => CoreUse::Neutral,
        _ => CoreUse::Phase,
    }
}

/// Cores and cross-section written in a cable designation: `5x2,5` and `3G1.5` (cores × mm²), `2x2x0,8` (pairs ×
/// cores × wire diameter in mm, telecom style), or only `2,5 mm²`.
pub fn core_size(s: &str) -> Option<(Option<u32>, Option<f64>)> {
    let s: String = s.to_lowercase().replace(',', ".").replace('×', "x");
    let c: Vec<char> = s.chars().collect();
    let number = |i: usize| -> Option<(f64, usize)> {
        let j = (i..c.len()).find(|j| !(c[*j].is_ascii_digit() || c[*j] == '.')).unwrap_or(c.len());
        let t: String = c[i..j].iter().collect();
        t.trim_end_matches('.').parse::<f64>().ok().map(|v| (v, j))
    };
    let skip_spaces = |mut i: usize| {
        while i < c.len() && c[i] == ' ' {
            i += 1;
        }
        i
    };
    let mut i = 0;
    let mut alone: Option<f64> = None;
    while i < c.len() {
        let starts = c[i].is_ascii_digit() && (i == 0 || !(c[i - 1].is_ascii_alphanumeric() || c[i - 1] == '.'));
        if !starts {
            i += 1;
            continue;
        }
        let Some((a, j)) = number(i) else {
            i += 1;
            continue;
        };
        let k = skip_spaces(j);
        if k < c.len() && (c[k] == 'x' || c[k] == 'g') && a.fract() == 0.0 && a >= 1.0 {
            let m = skip_spaces(k + 1);
            if let Some((b, n)) = (m < c.len() && c[m].is_ascii_digit()).then(|| number(m)).flatten() {
                let p = skip_spaces(n);
                if p < c.len() && c[p] == 'x' {
                    let q = skip_spaces(p + 1);
                    if let Some((d, _)) = (q < c.len() && c[q].is_ascii_digit()).then(|| number(q)).flatten() {
                        let mm2 = (std::f64::consts::PI * d * d / 4.0 * 100.0).round() / 100.0;
                        return Some((Some((a * b) as u32), Some(mm2)));
                    }
                }
                return Some((Some(a as u32), Some(b)));
            }
        }
        if alone.is_none() && s[s.char_indices().nth(k).map(|x| x.0).unwrap_or(s.len())..].starts_with("mm") {
            alone = Some(a);
        }
        i = j.max(i + 1);
    }
    alone.map(|v| (None, Some(v)))
}

/// Does a cable designation name a shield? `(ST)` (J-Y(ST)Y), `CY` (LiYCY, NYCY, ÖLFLEX … CY), `C11Y`, `CWY` or the
/// words for it.
pub fn is_shielded(s: &str) -> bool {
    let up = s.to_uppercase();
    ["(ST)", "CY", "C11Y", "CWY", "GESCHIRMT", "SCHIRM", "SHIELD"].iter().any(|m| up.contains(m))
}

impl Cable {
    /// The cable with the type data of `t` (from the article master with `origin`, or estimated): what the cable has
    /// not got or has only estimated it takes from the type; what was set or stored at the cable stays. Its cores are
    /// those of the type, each with what was set at it; a core the type does not know stays as it is.
    pub fn typed(&self, t: &CableType, origin: Origin) -> Cable {
        let mut c = self.clone();
        let a: &mut CableAttrs = &mut c.attrs;
        take(&mut a.cores, (!t.cores.is_empty()).then_some(t.cores.len() as u32), origin);
        take(&mut a.cross_section_mm2, t.cross_section_mm2, origin);
        take(&mut a.shielded, t.shielded, origin);
        take(&mut a.outer_diameter_mm, t.outer_diameter_mm, origin);
        let mut cores: Vec<Core> = t
            .cores
            .iter()
            .map(|ct| {
                let own = self.cores.iter().find(|x| x.name == ct.name);
                let mut k = own.cloned().unwrap_or_else(|| Core { name: ct.name.clone(), ..Core::default() });
                take(&mut k.color, ct.color, origin);
                take(&mut k.usage, ct.usage, origin);
                take(&mut k.cross_section_mm2, t.cross_section_mm2, origin);
                k
            })
            .collect();
        cores.extend(self.cores.iter().filter(|x| !t.cores.iter().any(|ct| ct.name == x.name)).cloned());
        c.cores = cores;
        c
    }
}

/// A value of the type replaces one that is missing or only estimated.
fn take<T>(have: &mut Option<Known<T>>, from: Option<T>, origin: Origin) {
    if let (true, Some(v)) = (have.as_ref().is_none_or(|k| k.origin == Origin::Estimated), from) {
        *have = Some(Known::new(v, origin));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CableId;

    #[test]
    fn sizes_come_from_the_designation() {
        assert_eq!(core_size("NYM-J 5x2,5"), Some((Some(5), Some(2.5))));
        assert_eq!(core_size("H05VV-F 3G1.5"), Some((Some(3), Some(1.5))), "the 05 of the type is no size");
        assert_eq!(core_size("LiYCY 4 x 0,75 mm²"), Some((Some(4), Some(0.75))));
        assert_eq!(core_size("J-Y(ST)Y 2x2x0,8"), Some((Some(4), Some(0.5))), "pairs × cores × wire diameter");
        assert_eq!(core_size("NYCY 4x10/10"), Some((Some(4), Some(10.0))));
        assert_eq!(core_size("2,5 mm²"), Some((None, Some(2.5))));
        assert_eq!(core_size("ÖLFLEX CLASSIC 110 CY"), None);
    }

    #[test]
    fn a_designation_gives_coloured_or_numbered_cores_and_the_shield() {
        let colours = |d: &str| from_designation(d).unwrap().cores.iter().map(|c| c.color.map(CoreColor::code).unwrap_or("-")).collect::<Vec<_>>().join(" ");
        assert_eq!(colours("NYM-J 5x2,5"), "GNYE BU BN BK GY");
        assert_eq!(colours("NYM-O 3x1,5"), "BN BK GY");
        assert_eq!(colours("H07RN-F 3G2,5"), "GNYE BU BN");
        assert_eq!(colours("YSLY-JZ 7x1"), "- - - - - - GNYE", "numbered, the green-yellow one last");
        let t = from_designation("NYM-J 5x2,5").unwrap();
        assert_eq!((t.cross_section_mm2, t.shielded), (Some(2.5), Some(false)));
        assert_eq!(t.cores.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "4", "5"]);
        assert_eq!(t.cores[0].usage, Some(CoreUse::Protective));
        assert_eq!(from_designation("LiYCY 4x0,75").unwrap().shielded, Some(true));
        assert!(from_designation("Kabel").is_none());
    }

    #[test]
    fn a_cable_takes_the_type_data_but_keeps_what_was_set_at_it() {
        let set_colour = Core { name: "2".into(), color: Some(Known::set(CoreColor::Black)), ..Core::default() };
        let attrs = CableAttrs { shielded: Some(Known::set(true)), cores: Some(Known::estimated(3)), ..CableAttrs::default() };
        let c = Cable { id: CableId::from_i64(1), tag: "W1".into(), plant: String::new(), place: String::new(), attrs, cores: vec![set_colour], placements: vec![] };
        let typed = c.typed(&from_designation("NYM-J 5x2,5").unwrap(), Origin::Stored);
        assert_eq!(typed.attrs.cores, Some(Known::stored(5)), "an estimate gives way to the article master");
        assert_eq!(typed.attrs.shielded, Some(Known::set(true)), "what was set stays");
        assert_eq!(typed.cores.len(), 5);
        assert_eq!(typed.cores[1].color, Some(Known::set(CoreColor::Black)), "the colour set at a core stays");
        assert_eq!(typed.cores[2].color, Some(Known::stored(CoreColor::Brown)));
        assert_eq!(typed.cores[4].cross_section_mm2, Some(Known::stored(2.5)));
    }
}
