//! The recognition hint and the filter for results that did not come from the recording.

/// Domain terms for the recognition hint (Whisper `prompt`): clearly improves
/// spelling and recognition of electrical terms.
pub const DOMAIN_VOCABULARY: &[&str] = &[
    "Schütz",
    "Hilfsschütz",
    "Motorschutzschalter",
    "Leitungsschutzschalter",
    "FI-Schutzschalter",
    "Klemmleiste",
    "Klemme",
    "Kennzeichen",
    "Querverweis",
    "Stromlaufplan",
    "Schaltschrank",
    "Klemmenplan",
    "Betriebsmittel",
    "Spule",
    "Schliesser",
    "Öffner",
    "Wechsler",
    "PE",
    "N",
    "L1",
    "L2",
    "L3",
    "-K1",
    "-Q1",
    "-F1",
    "-X1",
    "-M1",
    "SPS",
    "Frequenzumrichter",
    "Zeitrelais",
    "Blatt",
];

/// Words of a text for comparison: lower case, without punctuation (a leading `-` of
/// tags like `-K1` stays).
pub(super) fn words(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '.' | ':' | '!' | '?' | '"' | '„' | '“' | '(' | ')'))
        .map(|w| w.trim_end_matches('-').to_lowercase())
        .filter(|w| !w.is_empty() && w != "-")
        .collect()
}

/// A result that does not come from the recording: on silence or noise Whisper tends to return the
/// hint text (`prompt`) or typical subtitle phrases. Such results count as
/// "nothing understood".
pub fn is_hallucination(text: &str, hint: &str) -> bool {
    let low = text.trim().to_lowercase();
    if low.is_empty() {
        return false;
    }
    const PHRASES: &[&str] = &["untertitel", "amara.org", "vielen dank fürs zuschauen", "vielen dank für's zuschauen", "danke fürs zuschauen", "bis zum nächsten mal"];
    // a phrase only when it makes up almost the whole text (otherwise it is a real sentence containing it)
    if PHRASES.iter().any(|f| low.contains(f) && low.chars().count() <= f.chars().count() + 30) {
        return true;
    }
    // hint text echoed: at least 4 words of the term list in the same order
    // in a row (a real task never lists terms in list order)
    let (t, h) = (words(text), words(hint));
    let mut best = 0;
    for i in 0..t.len() {
        for j in 0..h.len() {
            let mut k = 0;
            while i + k < t.len() && j + k < h.len() && t[i + k] == h[j + k] {
                k += 1;
            }
            best = best.max(k);
        }
    }
    // echoed = a long run from the list that makes up almost the whole text
    // ("PE, N, L1, L2 an die Klemmleiste -X1" is a real task)
    best >= 4 && best * 10 >= t.len() * 8
}
