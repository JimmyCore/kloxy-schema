//! Words replaced in the texts of a copy: a sheet copied for another plant (`H12` → `H13`) and tags that carry the
//! number of their sheet (`-132K5` on sheet 132 → `-142K5` on sheet 142).

/// Replaces whole words: `H12` in "H12.PU61" and "H12 Gruppe", not in "H120" or "AH12".
pub fn swap_words(text: &str, swaps: &[(String, String)]) -> String {
    let mut out = text.to_string();
    for (a, b) in swaps {
        if a.is_empty() || a == b {
            continue;
        }
        let mut res = String::with_capacity(out.len());
        let mut rest = out.as_str();
        let mut prev: Option<char> = None;
        while let Some(i) = rest.find(a.as_str()) {
            let before = rest[..i].chars().next_back().or(if i == 0 { prev } else { None });
            let after = rest[i + a.len()..].chars().next();
            let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            res.push_str(&rest[..i]);
            if word(before) || word(after) {
                res.push_str(a);
            } else {
                res.push_str(b);
            }
            prev = a.chars().next_back();
            rest = &rest[i + a.len()..];
        }
        res.push_str(rest);
        out = res;
    }
    out
}

/// Tag `-132K5` on page 132 → `-142K5` on page 142 (only when the page number is followed by a letter).
pub fn swap_page_prefix(tag: &str, from: &str, to: &str) -> String {
    let lead: String = tag.chars().take_while(|c| matches!(c, '-' | '=' | '+')).collect();
    let body = &tag[lead.len()..];
    match body.strip_prefix(from) {
        Some(rest) if rest.chars().next().is_some_and(|c| c.is_alphabetic()) => format!("{lead}{to}{rest}"),
        _ => tag.to_string(),
    }
}

/// How many texts of the copy of a sheet the original does not have: the free and device texts that the replaced words and
/// the new sheet number changed. The same on both stores, as it reads the model.
pub fn texts_changed(original: &crate::Sheet, copy: &crate::Sheet) -> usize {
    let mut left: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for t in original.texts.iter().map(|t| t.text.as_str()).chain(original.dev_texts().map(|t| t.text.as_str())) {
        *left.entry(t).or_default() += 1;
    }
    let mut changed = 0;
    for t in copy.texts.iter().map(|t| t.text.as_str()).chain(copy.dev_texts().map(|t| t.text.as_str())).filter(|t| !t.trim().is_empty()) {
        match left.get_mut(t) {
            Some(n) if *n > 0 => *n -= 1,
            _ => changed += 1,
        }
    }
    changed
}

/// Reihenfolge der Klemmen im Klemmenplan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TerminalOrder {
    /// wie eingefügt (Reihenfolge der KLEMMEN, wie EWF selbst)
    #[default]
    Ewf,
    /// nach Leiste, dann nach Klemmennummer
    Strip,
}

/// Sortierschlüssel „natürlich“: Zahlen als Zahlen (`2` vor `10`), Buchstaben ohne Gross/Klein.
pub fn natural_key(s: &str) -> Vec<(u8, String, u64)> {
    let mut out = Vec::new();
    let mut chars = s.trim().chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut d = String::new();
            while let Some(&c) = chars.peek().filter(|c| c.is_ascii_digit()) {
                d.push(c);
                chars.next();
            }
            out.push((1, String::new(), d.parse().unwrap_or(u64::MAX)));
        } else {
            let mut t = String::new();
            while let Some(&c) = chars.peek().filter(|c| !c.is_ascii_digit()) {
                t.extend(c.to_lowercase());
                chars.next();
            }
            out.push((0, t, 0));
        }
    }
    out
}

/// The first web address in a text ("https://…", "http://…", "www.…"), with
/// trailing punctuation removed; "www." gets "https://".
pub fn url_in(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let start = ["https://", "http://", "www."].iter().filter_map(|p| lower.find(p)).min()?;
    let rest = &text[start..];
    let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>' | '«' | '»')).unwrap_or(rest.len());
    let url = rest[..end].trim_end_matches(['.', ',', ';', ':', ')', ']', '!', '?']);
    if url.len() < 8 || !url[4..].contains('.') {
        return None;
    }
    Some(if url.to_ascii_lowercase().starts_with("www.") { format!("https://{url}") } else { url.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_and_page_prefixes_are_replaced() {
        let sw = vec![("H12".to_string(), "H13".to_string())];
        assert_eq!(swap_words("H12.PU61.SB01", &sw), "H13.PU61.SB01");
        assert_eq!(swap_words("H120 AH12 H12x", &sw), "H120 AH12 H12x");
        assert_eq!(swap_page_prefix("-132K5", "132", "142"), "-142K5");
        assert_eq!(swap_page_prefix("-1325", "132", "142"), "-1325");
    }

    #[test]
    fn the_texts_a_copy_does_not_share_with_its_original_are_counted() {
        let text = |s: &str| crate::FreeText { id: crate::ElementId::default(), text: s.into(), at: [0.0, 0.0], size: 10.0, bold: false, font: String::new(), placement: None };
        let (mut a, mut b) = (crate::Sheet::default(), crate::Sheet::default());
        a.texts = vec![text("H12 Pumpe"), text("Heizung"), text("Heizung")];
        b.texts = vec![text("H13 Pumpe"), text("Heizung"), text("Heizung"), text("")];
        assert_eq!(texts_changed(&a, &b), 1);
        assert_eq!(texts_changed(&a, &a), 0);
    }
}
