//! Choosing sheets: circuit sheets, the model for a new sheet and its number.

use super::learn::sample;
use kxewf::doc::Doc;
use kxewf::session::Session;

/// Is this a circuit sheet (terminals, protection, field devices or rails)?
pub fn is_circuit_sheet(doc: &Doc) -> bool {
    let h = doc.header();
    !sample(&kxewf::model::sheet(doc), &h).is_empty()
}

/// Model for a new circuit sheet: `page` itself if it is one, otherwise the nearest circuit sheet (looking at most 60
/// sheets far). So a new sheet never gets the form of the cover sheet just because the user is standing there.
pub fn model_sheet(s: &mut Session, page: i64) -> i64 {
    let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    nums.sort_by_key(|n| ((*n - page).abs(), *n < page));
    for n in nums.into_iter().take(60) {
        if s.ensure_loaded(n).is_ok() && s.doc(n).is_some_and(is_circuit_sheet) {
            return n;
        }
    }
    page
}

/// Number for a new sheet with title `title` when none is given: if the title starts with a plant code that exists
/// (`H12 …`), the sheet goes after the sheets of that plant; if the code is new (`H13 …`), into the next free block of
/// ten after the last plant of the same trade. Otherwise the next free number after `like`.
pub fn new_page_number(pages: &[(i64, String)], title: &str, like: i64) -> Option<i64> {
    use kxewf::session::pages::{is_plant_code, plants_of};
    let taken = |n: i64| pages.iter().any(|p| p.0 == n);
    let after = |n: i64| (n + 1..10000).find(|x| !taken(*x));
    let Some(code) = title.split_whitespace().next().filter(|w| is_plant_code(w)) else { return after(like) };
    let plants = plants_of(pages);
    if let Some(p) = plants.iter().find(|p| p.0.eq_ignore_ascii_case(code)) {
        return after(p.2.iter().copied().max().unwrap_or(like));
    }
    let split = |c: &str| -> (String, i64) {
        let l: String = c.chars().take_while(|ch| ch.is_ascii_alphabetic()).collect::<String>().to_uppercase();
        let d = c[l.len()..].parse().unwrap_or(0);
        (l, d)
    };
    let (letters, number) = split(code);
    // the plant of the same trade with the largest smaller number, otherwise the last of this trade
    let same: Vec<(i64, i64)> = plants.iter().filter(|p| split(&p.0).0 == letters).map(|p| (split(&p.0).1, p.2.iter().copied().max().unwrap_or(0))).collect();
    let prev = same.iter().filter(|p| p.0 < number).max_by_key(|p| p.0).or_else(|| same.iter().max_by_key(|p| p.0));
    match prev {
        Some((_, last)) => (1..=999).map(|k| (last / 10 + k) * 10).find(|s| (*s..*s + 10).all(|n| !taken(n))).or_else(|| after(*last)),
        None => after(like),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_sheet_goes_where_its_plant_is() {
        let p = |n: i64, t: &str| (n, t.to_string());
        let pages = vec![
            p(1, "Deckblatt"),
            p(2, "Adressen"),
            p(100, "H01 Fernwärme / Anlagedeckblatt"),
            p(101, "H01 Fernwärme Pumpe"),
            p(130, "H12 Gruppe FBH / Anlagedeckblatt"),
            p(131, "H12 Gruppe FBH Pumpe"),
            p(200, "L01 Lüftung"),
        ];
        // existing plant: after its sheets
        assert_eq!(new_page_number(&pages, "H12 Gruppe FBH Ventil", 1), Some(132));
        // new plant: next free block of ten after the plant before it, not sheet 3
        assert_eq!(new_page_number(&pages, "H13 Heizgruppe", 1), Some(140));
        assert_eq!(new_page_number(&pages, "H02 Boiler", 1), Some(110));
        // without a code: after the model
        assert_eq!(new_page_number(&pages, "Klappenantriebe", 131), Some(132));
        assert_eq!(new_page_number(&pages, "K01 Kälte", 131), Some(132));
    }
}
