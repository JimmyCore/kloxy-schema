//! AKS addresses: the rule that tells them apart and their parsing.

use crate::session::datapoints::Channel;

/// How AKS addresses look.
#[derive(Clone, Debug, PartialEq)]
pub struct AksRule {
    /// separator between the levels (`L01.TF21.MW01`)
    pub sep: char,
    /// data point codes and the channel type they belong to
    pub codes: Vec<(String, Channel)>,
}

impl Default for AksRule {
    fn default() -> Self {
        let c = |s: &str, ch| (s.to_string(), ch);
        AksRule { sep: '.', codes: vec![c("MW", Channel::Ai), c("BM", Channel::Di), c("SM", Channel::Di), c("SB", Channel::Do), c("SW", Channel::Ao)] }
    }
}

impl AksRule {
    pub(super) fn channel_of_code(&self, code: &str) -> Option<Channel> {
        self.codes.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)).map(|(_, ch)| *ch)
    }

    /// Code used for a new text on a channel of this type (the first one listed).
    pub(super) fn code_for(&self, ch: Channel) -> Option<&str> {
        self.codes.iter().find(|(_, c)| *c == ch).map(|(s, _)| s.as_str())
    }
}

/// A parsed AKS address: levels before the data point (`["L01", "TF21"]`) and the data point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aks {
    pub levels: Vec<String>,
    /// data point code and number (`("MW", 1)`)
    pub point: Option<(String, u32)>,
}

impl Aks {
    pub fn prefix(&self, sep: char) -> String {
        self.levels.join(&sep.to_string())
    }

    pub fn text(&self, sep: char) -> String {
        match &self.point {
            Some((c, n)) => format!("{}{sep}{c}{n:02}", self.prefix(sep)),
            None => self.prefix(sep),
        }
    }
}

/// Letters followed by digits ("TF21", "MW01"): (letters, number).
fn code_num(seg: &str) -> Option<(String, u32)> {
    let letters: String = seg.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let digits = &seg[letters.len()..];
    if letters.is_empty() || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((letters, digits.parse().ok()?))
}

/// Parses one token. A data point needs a known code in the last level; without one the token is
/// an aggregate address, which needs at least one level of the form letters + digits at its end.
pub fn parse_aks(token: &str, rule: &AksRule) -> Option<Aks> {
    let t = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    // at least two levels: a lone "PT100" or "B1" in a field is no address
    if t.is_empty() || !t.contains(rule.sep) {
        return None;
    }
    let segs: Vec<&str> = t.split(rule.sep).collect();
    if segs.iter().any(|s| s.is_empty() || !s.chars().all(|c| c.is_ascii_alphanumeric())) {
        return None;
    }
    let mut levels: Vec<String> = segs.iter().map(|s| s.to_string()).collect();
    let mut point = None;
    if levels.len() >= 2 {
        if let Some((c, n)) = code_num(levels.last().unwrap()) {
            if rule.channel_of_code(&c).is_some() {
                point = Some((c.to_ascii_uppercase(), n));
                levels.pop();
            }
        }
    }
    // the aggregate level: letters + digits (TF21, PU001)
    code_num(levels.last()?)?;
    Some(Aks { levels, point })
}

/// First AKS-like token of a text (`want_point`: only data point addresses).
pub(super) fn find_aks(text: &str, rule: &AksRule, want_point: bool) -> Option<(Aks, String)> {
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').find_map(|tok| {
        let a = parse_aks(tok, rule)?;
        (!want_point || a.point.is_some()).then(|| (a, tok.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_string()))
    })
}

/// Same address when the shorter one is the end of the longer (`H.L01.TF21` = `L01.TF21`).
pub(super) fn same_prefix(a: &[String], b: &[String]) -> bool {
    let n = a.len().min(b.len());
    n > 0 && a[a.len() - n..].iter().zip(&b[b.len() - n..]).all(|(x, y)| x.eq_ignore_ascii_case(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_addresses() {
        let r = AksRule::default();
        let a = parse_aks("L01.TF21.MW01", &r).unwrap();
        assert_eq!(a.levels, vec!["L01", "TF21"]);
        assert_eq!(a.point, Some(("MW".into(), 1)));
        assert_eq!(a.text('.'), "L01.TF21.MW01");
        let b = parse_aks("L01.TF21", &r).unwrap();
        assert_eq!(b.point, None);
        assert!(parse_aks("TF21", &r).is_none(), "one level is no address");
        assert!(parse_aks("PT100", &r).is_none());
        // not an AKS
        assert!(parse_aks("DE1.1", &r).is_some_and(|a| a.point.is_none()) || parse_aks("DE1.1", &r).is_none());
        assert!(parse_aks("Vorlauf", &r).is_none());
        assert!(parse_aks("24V", &r).is_none());
        assert!(parse_aks("L01..TF21", &r).is_none());
        // unknown code: an aggregate level, not a data point
        assert_eq!(parse_aks("L01.TF21.XY01", &r).unwrap().point, None);
        assert!(same_prefix(&b.levels, &["TF21".to_string()]));
        assert!(!same_prefix(&b.levels, &["TF22".to_string()]));
        assert_eq!(find_aks("Vorlauf L01.TF21.MW01", &r, true).unwrap().1, "L01.TF21.MW01");
        assert!(find_aks("L01.TF21", &r, true).is_none());
    }
}
