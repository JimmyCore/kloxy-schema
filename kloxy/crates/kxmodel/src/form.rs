//! What the data fields of a form show: facts of the sheet and of the book. Every store fills the fields with these
//! rules after the book changed, so a sheet shows the same on every store.

use crate::PageHeader;

/// The facts of one sheet that its form fields show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetFacts {
    pub number: i64,
    pub title: String,
    /// plant (`=`) and place (`+`) without their sign
    pub plant: String,
    pub place: String,
    /// revision index as written (`-` before the first revision)
    pub index: String,
    /// day the sheet was made, `yyyy-mm-dd`
    pub created: String,
}

/// The facts of the book: the numbers of the sheets in the order of the book and the three project texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookFacts {
    pub numbers: Vec<i64>,
    pub project: [String; 3],
}

/// The text of the data field `key` on `sheet`. `None`: the key is not a fact of the book (the field keeps its text),
/// or the sheet is not in the book.
pub fn field_text(key: &str, sheet: &SheetFacts, book: &BookFacts) -> Option<String> {
    let nums = &book.numbers;
    let pos = nums.iter().position(|n| *n == sheet.number)?;
    let signed = |sign: char, v: &str| if v.is_empty() { String::new() } else { format!("{sign}{v}") };
    Some(match key {
        "Pge_num" => sheet.number.to_string(),
        "Pge_lst" => nums.last().copied().unwrap_or(sheet.number).to_string(),
        "Pge_nxt" => nums.get(pos + 1).map(|n| n.to_string()).unwrap_or_default(),
        "Pge_prv" => pos.checked_sub(1).and_then(|i| nums.get(i)).map(|n| n.to_string()).unwrap_or_default(),
        "Pge_tit_0" => sheet.title.clone(),
        "Pge_anl" => signed('=', &sheet.plant),
        "Pge_ort" => signed('+', &sheet.place),
        "Pge_idx" => sheet.index.clone(),
        "Pro_0" => book.project[0].clone(),
        "Pro_1" => book.project[1].clone(),
        "Pro_2" => book.project[2].clone(),
        k if k.starts_with("Pge_cre_") => format_date(&sheet.created, &k["Pge_cre_".len()..]),
        _ => return None,
    })
}

/// The path number a field above the paths shows: `sheet.path` of the path its middle `x` lies in.
pub fn path_text(number: i64, header: &PageHeader, x: f64) -> String {
    format!("{number}.{}", header.path_at(x))
}

/// Today as `yyyy-mm-dd` (UTC), the day a new sheet is made.
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (y, m, d) = civil_from_days(secs.div_euclid(86400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Year, month and day of the day `z` days after 1970-01-01.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// A day `yyyy-mm-dd` written after `fmt` (`dd.MM.yyyy`, `d.M.yy` …); anything else stays as it is.
pub fn format_date(iso: &str, fmt: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() != 3 {
        return iso.into();
    }
    let (y, m, d) = (p[0], p[1], p[2]);
    let mi: u32 = m.parse().unwrap_or(1);
    let di: u32 = d.parse().unwrap_or(1);
    fmt.replace("yyyy", y).replace("yy", y.get(2..).unwrap_or(y)).replace("dd", &format!("{di:02}")).replace("MM", &format!("{mi:02}")).replace('d', &di.to_string()).replace('M', &mi.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> BookFacts {
        BookFacts { numbers: vec![1, 10, 11, 20], project: ["Mehrzweckhalle".into(), "Nord".into(), String::new()] }
    }

    fn sheet(number: i64) -> SheetFacts {
        SheetFacts { number, title: "Einspeisung".into(), plant: "H12".into(), place: String::new(), index: "-".into(), created: "2026-03-07".into() }
    }

    #[test]
    fn fields_show_the_sheet_its_neighbours_and_the_project() {
        let (b, s) = (book(), sheet(10));
        let f = |k: &str| field_text(k, &s, &b);
        assert_eq!(f("Pge_num").as_deref(), Some("10"));
        assert_eq!(f("Pge_prv").as_deref(), Some("1"));
        assert_eq!(f("Pge_nxt").as_deref(), Some("11"));
        assert_eq!(f("Pge_lst").as_deref(), Some("20"));
        assert_eq!(f("Pge_tit_0").as_deref(), Some("Einspeisung"));
        assert_eq!(f("Pge_anl").as_deref(), Some("=H12"));
        assert_eq!(f("Pge_ort").as_deref(), Some(""), "no place, no sign");
        assert_eq!(f("Pro_1").as_deref(), Some("Nord"));
        assert_eq!(f("Pge_cre_dd.MM.yyyy").as_deref(), Some("07.03.2026"));
        assert_eq!(f("Logo"), None, "not a fact of the book");
        assert_eq!(field_text("Pge_num", &sheet(99), &b), None, "a sheet outside the book");
        assert_eq!(field_text("Pge_prv", &sheet(1), &b).as_deref(), Some(""), "the first has no previous");
    }

    #[test]
    fn days_are_counted_from_1970() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20404), (2025, 11, 12));
        assert_eq!(civil_from_days(19782), (2024, 2, 29));
        assert_eq!(today().len(), 10);
    }

    #[test]
    fn dates_follow_their_pattern() {
        assert_eq!(format_date("2026-03-07", "dd.MM.yyyy"), "07.03.2026");
        assert_eq!(format_date("2026-03-07", "d.M.yy"), "7.3.26");
        assert_eq!(format_date("bald", "dd.MM.yyyy"), "bald");
    }
}
