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
}
