//! Befehlsargumente lesen: eine gemeinsame Stelle für `schlüssel=wert;…` (vorher in acht Modulen je einmal).

/// `arg` als Schlüssel/Wert-Liste (Schlüssel klein). Ein Teil ohne `=` hat den Schlüssel `""`.
pub(crate) fn parse_args(arg: Option<&str>) -> Vec<(String, String)> {
    arg.unwrap_or("")
        .split(';')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| match t.split_once('=') {
            Some((k, v)) => (k.trim().to_lowercase(), v.trim().to_string()),
            None => (String::new(), t.to_string()),
        })
        .collect()
}

/// Wert des ersten Schlüssels aus `keys`, der in `args` vorkommt.
pub(crate) fn get<'a>(args: &'a [(String, String)], keys: &[&str]) -> Option<&'a str> {
    args.iter().find(|(k, _)| keys.contains(&k.as_str())).map(|(_, v)| v.as_str())
}

/// Der erste Teil ohne Schlüssel (Kurzform: `io.module` mit `-A1`).
pub(crate) fn bare(args: &[(String, String)]) -> Option<&str> {
    args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.as_str())
}

/// Ja-Werte der Befehlsparameter (`ja`, `1`, `true` …).
pub(crate) fn yes(v: &str) -> bool {
    matches!(v.trim().to_lowercase().as_str(), "1" | "ja" | "j" | "true" | "wahr" | "an" | "ein" | "yes")
}

/// Kennzeichen ohne führendes `-`, `=`, `+`, klein: zum Vergleichen.
pub(crate) fn norm_tag(t: &str) -> String {
    t.trim().trim_start_matches(['-', '=', '+']).to_lowercase()
}
