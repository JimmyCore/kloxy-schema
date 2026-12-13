//! Tagging by path: the tag of a device follows from sheet, tag letter and path (`-101M2` = motor on sheet 101, path 2).
//! The pattern is adjustable ([`DEFAULT_PATTERN`], `{bk}{blatt}{pfad}` gives `-M1012`). Several equal ones in one path
//! get an index in reading order (`-101X2.1`, `-101X2.2`).
//!
//! This module names; the stores rename. [`names`] gives every unit (a device at its main symbol) its tag:
//! * **Stable index** (default): a tag that fits its place (`262B1` in path 1 of sheet 262, also `714W4.2`) stays. Only
//!   moved, new or duplicate devices get a new one: the base name if it is free, else the smallest free index.
//! * **Reorder:** all in one path get `.1`, `.2` in reading order; when one is left the index drops.
//!
//! Tags of devices that do not take part (cables kept running, fixed ones, devices without a tag letter) count as taken.

use std::collections::{BTreeMap, HashMap, HashSet};

/// What the rule changed: (old, new) tag as text and the number of renumbered terminals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathTagReport {
    pub renamed: Vec<(String, String)>,
    pub terminals: usize,
}

/// Default pattern: sheet, tag letter, path (`101M2`).
pub const DEFAULT_PATTERN: &str = "{blatt}{bk}{pfad}";

/// Pattern for the numbering kind in the header `bmk` (first part before `_`): `bks` = sheet, tag letter, column (`101M2`),
/// `kbs` = tag letter, sheet, column (`M1012`). Other kinds (`knn`, `man` ...) are not by path: `None`.
pub fn mode_pattern(mode: &str) -> Option<&'static str> {
    match mode.trim().split('_').next().unwrap_or("") {
        "bks" => Some(DEFAULT_PATTERN),
        "kbs" => Some("{bk}{blatt}{pfad}"),
        _ => None,
    }
}

/// How the rule works. `Default` = like a finished project "Nach Pfad": stable index, cables by path, strips stay whole.
#[derive(Clone, Debug, PartialEq)]
pub struct PathTagOptions {
    /// pattern (`{blatt}`, `{bk}`, `{pfad}`), empty = [`DEFAULT_PATTERN`]
    pub pattern: String,
    /// reassign all indexes per path in reading order (otherwise fitting tags stay)
    pub reorder: bool,
    /// terminals standing apart in another path become a strip of their own
    pub split_strips: bool,
    /// cables by path (otherwise running, not touched by the rule)
    pub cables: bool,
}

impl Default for PathTagOptions {
    fn default() -> Self {
        PathTagOptions { pattern: String::new(), reorder: false, split_strips: false, cables: true }
    }
}

impl PathTagOptions {
    /// Only a pattern, otherwise the defaults.
    pub fn with_pattern(pattern: &str) -> Self {
        PathTagOptions { pattern: pattern.to_string(), ..Default::default() }
    }
}

/// Does `cur` fit the base name `base`: exactly it, or it with an index (`base.3`)?
pub fn fits_base(cur: &str, base: &str) -> bool {
    if cur.eq_ignore_ascii_case(base) {
        return true;
    }
    cur.len() > base.len() + 1
        && cur.is_char_boundary(base.len())
        && cur[..base.len()].eq_ignore_ascii_case(base)
        && cur.as_bytes()[base.len()] == b'.'
        && cur[base.len() + 1..].bytes().all(|b| b.is_ascii_digit())
        && !cur[base.len() + 1..].starts_with('0')
}

/// Is this a usable pattern? Tag letter and path must occur in it, otherwise the tags could not be read
/// unambiguously. Returns the message if not.
pub fn check_pattern(pattern: &str) -> Result<(), String> {
    if !pattern.contains("{bk}") || !pattern.contains("{pfad}") {
        return Err("Das Muster braucht {bk} (Kennbuchstabe) und {pfad}, z.B. {blatt}{bk}{pfad}.".into());
    }
    let rest = pattern.replace("{blatt}", "").replace("{bk}", "").replace("{pfad}", "");
    if rest.contains(['{', '}', ' ', '=', '+', '-']) {
        return Err(format!("Im Muster ist „{rest}“ nicht erlaubt: nur {{blatt}}, {{bk}}, {{pfad}} und Zeichen wie „.“ oder „_“."));
    }
    Ok(())
}

/// Tag without index from letter, sheet and path by `pattern` (empty = [`DEFAULT_PATTERN`]).
pub fn path_base(pattern: &str, letter: &str, page: i64, col: i64) -> String {
    let p = if pattern.trim().is_empty() { DEFAULT_PATTERN } else { pattern.trim() };
    p.replace("{blatt}", &page.to_string()).replace("{bk}", letter).replace("{pfad}", &col.to_string())
}

/// Where a unit stands: sheet, path, height from the top, x.
pub type PlaceKey = (i64, i64, f64, f64);

/// Distance (pt) to the previous terminal from which terminals of a strip in another path are a block of their own. Below it
/// they belong to the block before: a terminal just across the path border does not make a strip of its own yet.
pub const STRIP_GAP: f64 = 50.0;

/// The terminals of one strip (their places) in blocks: indexes into `places`, the blocks and the terminals in them in reading
/// order. A terminal starts a new block when it stands in another path than the start of the block and either on
/// another sheet or farther than [`STRIP_GAP`] from the terminal before it.
pub fn strip_blocks(places: &[PlaceKey]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by(|a, b| places[*a].partial_cmp(&places[*b]).unwrap_or(std::cmp::Ordering::Equal));
    let Some(&first) = order.first() else { return Vec::new() };
    let mut blocks: Vec<Vec<usize>> = vec![vec![first]];
    let mut start = places[first];
    for w in order.windows(2) {
        let (a, b) = (places[w[0]], places[w[1]]);
        let gap = ((a.3 - b.3).powi(2) + (a.2 - b.2).powi(2)).sqrt();
        if (b.0, b.1) != (start.0, start.1) && (b.0 != a.0 || gap > STRIP_GAP) {
            blocks.push(Vec::new());
            start = b;
        }
        blocks.last_mut().expect("at least one block").push(w[1]);
    }
    blocks
}

/// Plant, place and tag in upper case: two devices with the same key are the same device.
pub type TagKey = (String, String, String);

/// A unit the rule names: a device at its main symbol, or a part of a strip that becomes a strip of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// the device (tag record) the unit has today; units sharing it are pieces of one strip, the first keeps it
    pub device: i64,
    /// older units keep a fitting tag on a tie (the id of the main symbol)
    pub age: i64,
    pub letter: String,
    pub plant: String,
    pub place: String,
    pub key: PlaceKey,
    /// the tag today, without prefix
    pub current: String,
}

/// The tag of every unit by the rule, in the order of `units`, and per unit whether it is the first of its device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Naming {
    pub names: Vec<String>,
    pub first: Vec<bool>,
}

impl Naming {
    /// The units whose tag changes: a renamed device or a piece that leaves its strip.
    pub fn changes<'a>(&'a self, units: &'a [Unit]) -> impl Iterator<Item = usize> + 'a {
        (0..units.len()).filter(|i| !self.first[*i] || units[*i].current != self.names[*i])
    }
}

/// The tag key of `tag` at `plant` and `place`.
pub fn tag_key(tag: &str, plant: &str, place: &str) -> TagKey {
    (tag.trim().to_ascii_uppercase(), plant.to_string(), place.to_string())
}

/// Names `units` by `opts`; `reserved` are the tags of the devices that do not take part.
pub fn names(units: &[Unit], reserved: &HashSet<TagKey>, opts: &PathTagOptions) -> Naming {
    let mut first_of: HashMap<i64, usize> = HashMap::new();
    for (i, u) in units.iter().enumerate() {
        first_of.entry(u.device).or_insert(i);
    }
    let first: Vec<bool> = (0..units.len()).map(|i| first_of[&units[i].device] == i).collect();
    let base_of = |u: &Unit| path_base(&opts.pattern, &u.letter, u.key.0, u.key.1);
    let mut name: Vec<String> = vec![String::new(); units.len()];
    if opts.reorder {
        // per group (plant, place, base name): several get .1, .2 in reading order
        let mut groups: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
        for (i, u) in units.iter().enumerate() {
            groups.entry((u.plant.clone(), u.place.clone(), base_of(u))).or_default().push(i);
        }
        for ((plant, place, base), mut v) in groups {
            v.sort_by(|a, b| (units[*a].key.2, units[*a].key.3).partial_cmp(&(units[*b].key.2, units[*b].key.3)).unwrap_or(std::cmp::Ordering::Equal));
            let free = |t: &str| !reserved.contains(&tag_key(t, &plant, &place));
            if v.len() == 1 && free(&base) {
                name[v[0]] = base;
                continue;
            }
            let mut k = 1;
            for i in v {
                while !free(&format!("{base}.{k}")) {
                    k += 1;
                }
                name[i] = format!("{base}.{k}");
                k += 1;
            }
        }
    } else {
        // stable: fitting tags stay (on a tie the older device), the others in reading order get the base name or the
        // smallest free index
        let mut taken: HashSet<TagKey> = reserved.clone();
        let mut todo: Vec<usize> = Vec::new();
        let mut by_age: Vec<usize> = (0..units.len()).collect();
        by_age.sort_by_key(|i| units[*i].age);
        for i in by_age {
            let u = &units[i];
            if first[i] && fits_base(&u.current, &base_of(u)) && taken.insert(tag_key(&u.current, &u.plant, &u.place)) {
                name[i] = u.current.clone();
            } else {
                todo.push(i);
            }
        }
        todo.sort_by(|a, b| units[*a].key.partial_cmp(&units[*b].key).unwrap_or(std::cmp::Ordering::Equal));
        for i in todo {
            let u = &units[i];
            let base = base_of(u);
            let mut cand = base.clone();
            let mut k = 1;
            while !taken.insert(tag_key(&cand, &u.plant, &u.place)) {
                cand = format!("{base}.{k}");
                k += 1;
            }
            name[i] = cand;
        }
    }
    Naming { names: name, first }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(device: i64, letter: &str, key: PlaceKey, current: &str) -> Unit {
        Unit { device, age: device, letter: letter.into(), plant: String::new(), place: String::new(), key, current: current.into() }
    }

    #[test]
    fn pattern_and_base() {
        assert_eq!(path_base("", "M", 101, 2), "101M2");
        assert_eq!(path_base("{bk}{blatt}{pfad}", "M", 101, 2), "M1012");
        assert_eq!(path_base("{blatt}.{bk}{pfad}", "X", 400, 2), "400.X2");
        assert!(check_pattern("{blatt}{pfad}").is_err() && check_pattern("{blatt}-{bk}{pfad}").is_err());
        assert!(check_pattern("{blatt}_{bk}{pfad}").is_ok());
        assert!(fits_base("714W4.2", "714W4") && fits_base("714w4", "714W4") && !fits_base("714W41", "714W4") && !fits_base("714W4.", "714W4") && !fits_base("714W4.01", "714W4"));
        assert_eq!(mode_pattern("bks_pre_upr"), Some("{blatt}{bk}{pfad}"));
        assert_eq!(mode_pattern("kbs_pre"), Some("{bk}{blatt}{pfad}"));
        assert_eq!(mode_pattern("knn_pre_anl_upr_din"), None);
    }

    /// A fitting tag stays, a moved one gets the base name, a second one in the same path the smallest free index; a
    /// reserved tag is skipped.
    #[test]
    fn stable_names_keep_fitting_tags() {
        let units = [unit(1, "M", (101, 2, 0.0, 0.0), "101M2.3"), unit(2, "M", (101, 2, 10.0, 0.0), "M7"), unit(3, "K", (101, 4, 0.0, 0.0), "K1")];
        let reserved: HashSet<TagKey> = [tag_key("101K4", "", "")].into_iter().collect();
        let n = names(&units, &reserved, &PathTagOptions::default());
        assert_eq!(n.names, ["101M2.3", "101M2", "101K4.1"]);
        assert_eq!(n.changes(&units).collect::<Vec<_>>(), [1, 2]);
    }

    /// Reorder: several in a path get .1, .2 from the top; one alone gets the base name.
    #[test]
    fn reorder_numbers_from_the_top() {
        let units = [unit(1, "X", (101, 2, 50.0, 0.0), "X1"), unit(2, "X", (101, 2, 10.0, 0.0), "X2"), unit(3, "M", (102, 1, 0.0, 0.0), "102M1.4")];
        let n = names(&units, &HashSet::new(), &PathTagOptions { reorder: true, ..Default::default() });
        assert_eq!(n.names, ["101X2.2", "101X2.1", "102M1"]);
    }

    /// A second piece of the same device is not its first: it changes even with the same name.
    #[test]
    fn pieces_of_one_strip() {
        let units = [unit(5, "X", (101, 2, 0.0, 0.0), "101X2"), unit(5, "X", (101, 5, 0.0, 0.0), "101X2")];
        let n = names(&units, &HashSet::new(), &PathTagOptions::default());
        assert_eq!(n.first, [true, false]);
        assert_eq!(n.names, ["101X2", "101X5"]);
        assert_eq!(n.changes(&units).collect::<Vec<_>>(), [1]);
    }

    /// Terminals in another path far from the rest are a block of their own; one just across the border stays.
    #[test]
    fn strips_are_cut_into_blocks_by_path() {
        let near = [(101, 2, 10.0, 0.0), (101, 2, 40.0, 0.0), (101, 3, 60.0, 0.0)];
        assert_eq!(strip_blocks(&near), [vec![0, 1, 2]]);
        let apart = [(101, 5, 100.0, 0.0), (101, 2, 40.0, 0.0), (101, 2, 10.0, 0.0), (101, 5, 190.0, 0.0), (102, 2, 10.0, 0.0)];
        assert_eq!(strip_blocks(&apart), [vec![2, 1], vec![0, 3], vec![4]]);
        assert!(strip_blocks(&[]).is_empty());
    }
}
