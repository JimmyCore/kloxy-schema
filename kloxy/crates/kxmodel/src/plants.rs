//! Plants by page title: plant codes, the pages of a plant and compact page lists.

/// Plant code such as `H12`, `S01`, `L3`, `KL02`: 1 to 3 letters, then 1 to 3 digits.
pub fn is_plant_code(w: &str) -> bool {
    let letters = w.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    let digits = w.chars().skip(letters).take_while(|c| c.is_ascii_digit()).count();
    (1..=3).contains(&letters) && (1..=3).contains(&digits) && letters + digits == w.chars().count()
}

/// Plants by page titles (`H12 Gruppe FBH / Anlagedeckblatt`): code, name (title of the first page without code and
/// after " / "), pages.
pub fn plants_of(pages: &[(i64, String)]) -> Vec<(String, String, Vec<i64>)> {
    let mut out: Vec<(String, String, Vec<i64>)> = Vec::new();
    for (n, t) in pages {
        let Some(w) = t.split_whitespace().next() else { continue };
        if !is_plant_code(w) {
            continue;
        }
        match out.iter_mut().find(|p| p.0.eq_ignore_ascii_case(w)) {
            Some(p) => p.2.push(*n),
            None => {
                let rest = t.trim_start()[w.len()..].trim();
                let name = rest.split('/').next().unwrap_or("").trim().to_string();
                out.push((w.to_string(), name, vec![*n]));
            }
        }
    }
    out
}

/// Pages of plant `code` (title starts with it, any case; a leading `=` is ignored).
pub fn plant_pages_of(pages: &[(i64, String)], code: &str) -> Vec<i64> {
    let c = code.trim().trim_start_matches('=');
    pages.iter().filter(|(_, t)| t.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(c))).map(|p| p.0).collect()
}

/// `[3, 130, 131, 132, 140]` -> "3, 130-132, 140".
pub fn compact_pages(nums: &[i64]) -> String {
    let mut v = nums.to_vec();
    v.sort();
    v.dedup();
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        parts.push(match j - i {
            0 => v[i].to_string(),
            1 => format!("{}, {}", v[i], v[j]),
            _ => format!("{}–{}", v[i], v[j]),
        });
        i = j + 1;
    }
    parts.join(", ")
}

/// A function / aggregate of a page (column title).
#[derive(Clone, Debug, PartialEq)]
pub struct PageFunction {
    pub title: String,
    /// column (1-based) and the title text
    pub column: i64,
    pub obj: crate::ElementId,
    /// centre of the title (page coordinates)
    pub at: [f64; 2],
}

/// Pages of one plant / location.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageGroup {
    pub anl: String,
    pub ort: String,
    pub pages: Vec<(i64, String)>,
}
