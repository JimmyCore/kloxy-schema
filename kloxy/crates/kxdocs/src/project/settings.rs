//! Settings of the project (header of `main.ewm`) and the checked plan that changes them.

use kxewf::project::Project;
use kxewf::session::designation::Profile;
use kxewf::session::Session;
use kxsdk::project::sidecar::KProject;
use serde::Serialize;

/// Words of the line `option` in the project header of `main.ewm` (view options of EWF).
pub const OPTION_WORDS: [&str; 7] = ["snap", "grid", "lines", "trace", "color", "frame", "memos"];

/// Project settings from the header of `main.ewm` (and the tag profile and path rule from the sidecar).
#[derive(Serialize, Clone, Debug)]
pub struct ProjectSettings {
    pub is_project: bool,
    pub created: String,
    pub modified: String,
    /// project header 1–3 (Pro_0 … Pro_2); belongs to the project data, here for completeness
    pub header: [String; 3],
    /// standard, e.g. „DIN 40719-2“
    pub norm: String,
    /// tag format raw (`bmk`), e.g. „knn_pre_anl_upr_din“
    pub tag_format: String,
    /// numbering of tags: `man` by hand, `knn` consecutive, `nrm` per plant
    pub tag_mode: String,
    pub tag_prefix: bool,
    pub tag_upper: bool,
    pub tag_per_anl: bool,
    /// highest sheet number (`pages`)
    pub max_pages: i64,
    /// options switched on, from `OPTION_WORDS`
    pub options: Vec<String>,
    /// all possible options
    pub option_words: Vec<&'static str>,
    pub hide: String,
    /// logo id (`logo`), changed with the company profile
    pub logo: String,
    /// tag letters (sidecar): `din40719`, `81346-2009`, `81346-2020`
    pub tag_profile: String,
    pub tag_profiles: Vec<(String, String)>,
    /// path rule (with `bks`/`kbs`): own pattern (empty = by header), renumber the index, split strips, cables consecutive
    pub tag_pattern: String,
    pub tag_reorder: bool,
    pub tag_split_strips: bool,
    pub tag_cables_serial: bool,
}

/// Settings of the project (header of `main.ewm`). Single sheets have none: then everything is empty.
pub fn settings(s: Option<&Session>, kp: Option<&KProject>) -> ProjectSettings {
    let profiles = Profile::ALL.iter().map(|p| (p.id().to_string(), p.name().to_string())).collect();
    let Some(s) = s else {
        return ProjectSettings {
            is_project: false,
            created: String::new(),
            modified: String::new(),
            header: Default::default(),
            norm: String::new(),
            tag_format: String::new(),
            tag_mode: String::new(),
            tag_prefix: false,
            tag_upper: false,
            tag_per_anl: false,
            max_pages: 0,
            options: vec![],
            option_words: OPTION_WORDS.to_vec(),
            hide: String::new(),
            logo: String::new(),
            tag_profile: String::new(),
            tag_profiles: profiles,
            tag_pattern: String::new(),
            tag_reorder: false,
            tag_split_strips: false,
            tag_cables_serial: false,
        };
    };
    let p = s.project();
    let h = |k: &str| p.and_then(|p| p.header(k)).unwrap_or_default().trim().to_string();
    let f = s.tag_format();
    ProjectSettings {
        is_project: p.is_some(),
        created: h("create"),
        modified: h("modify"),
        header: s.project_header(),
        norm: h("norm"),
        tag_format: h("bmk"),
        tag_mode: f.mode,
        tag_prefix: f.prefix,
        tag_upper: f.upper,
        tag_per_anl: f.per_anl,
        max_pages: h("pages").parse().unwrap_or(0),
        options: h("option").split_whitespace().map(str::to_string).collect(),
        option_words: OPTION_WORDS.to_vec(),
        hide: h("hide"),
        logo: h("logo"),
        tag_profile: kp.map(|k| k.tag_profile.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| s.tag_profile.id().to_string()),
        tag_profiles: profiles,
        tag_pattern: kp.map(|k| k.tag_pattern.clone()).unwrap_or_default(),
        tag_reorder: kp.is_some_and(|k| k.tag_reorder),
        tag_split_strips: kp.is_some_and(|k| k.tag_split_strips),
        tag_cables_serial: kp.is_some_and(|k| k.tag_cables_serial),
    }
}

/// Settings of a kloxy project: the header record, the project texts, the letter profile and the path rule. What the
/// header of an EWF project says about the numbering kind follows the path rule here.
pub fn settings_kloxy(k: &kxkxp::store::Project) -> ProjectSettings {
    let rec = k.header().cloned().unwrap_or_default();
    let rule = k.path_rule();
    let format = kloxy_format(&rec.tag_format, rule);
    let parts: Vec<&str> = format.split('_').collect();
    let mode = parts.first().copied().filter(|m| !m.is_empty()).unwrap_or("knn").to_string();
    let rule = k.path_settings();
    ProjectSettings {
        is_project: true,
        created: String::new(),
        modified: String::new(),
        header: k.project_texts().clone(),
        norm: rec.norm,
        tag_format: format.clone(),
        tag_prefix: format.is_empty() || parts.contains(&"pre"),
        tag_upper: format.is_empty() || parts.contains(&"upr"),
        tag_per_anl: mode == "nrm",
        tag_mode: mode,
        max_pages: i64::from(rec.max_pages),
        options: rec.options,
        option_words: OPTION_WORDS.to_vec(),
        hide: rec.hide,
        logo: String::new(),
        tag_profile: Some(k.tag_profile()).filter(|t| !t.is_empty()).unwrap_or(Profile::default().id()).to_string(),
        tag_profiles: Profile::ALL.iter().map(|p| (p.id().to_string(), p.name().to_string())).collect(),
        // the pattern of the numbering kind is no own pattern
        tag_pattern: rule.map(|r| r.pattern.clone()).filter(|p| kxmodel::pathtags::mode_pattern(&mode_of_pattern(p)) != Some(p.as_str())).unwrap_or_default(),
        tag_reorder: rule.is_some_and(|r| r.reorder),
        tag_split_strips: rule.is_some_and(|r| r.split_strips),
        tag_cables_serial: rule.is_some_and(|r| r.running_cables),
    }
}

/// The numbering kind a pattern belongs to.
fn mode_of_pattern(pattern: &str) -> String {
    if pattern.trim().starts_with("{bk}") { "kbs" } else { "bks" }.to_string()
}

/// The tag format `raw` of the header record with its numbering kind as the path rule `rule` (on: by sheet and path, by the
/// pattern; off: the kind of the record unless that is by path) says.
fn kloxy_format(raw: &str, rule: Option<&kxkxp::file::PathTags>) -> String {
    let raw = raw.trim();
    let mut parts: Vec<&str> = if raw.is_empty() { vec![] } else { raw.split('_').collect() };
    let first = parts.first().copied().unwrap_or("");
    let by_path = matches!(first, "bks" | "kbs");
    let mode = match rule {
        Some(r) => Some(if r.pattern.trim().starts_with("{bk}") { "kbs" } else { "bks" }),
        None if by_path => Some("knn"),
        None => None,
    };
    match (mode, parts.is_empty()) {
        (Some(m), true) => return m.to_string(),
        (Some(m), false) => parts[0] = m,
        _ => {}
    }
    parts.join("_")
}

/// A switch of the path rule in the sidecar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RuleSwitch {
    Reorder,
    SplitStrips,
    CablesSerial,
}

impl RuleSwitch {
    fn get(self, k: &KProject) -> bool {
        match self {
            RuleSwitch::Reorder => k.tag_reorder,
            RuleSwitch::SplitStrips => k.tag_split_strips,
            RuleSwitch::CablesSerial => k.tag_cables_serial,
        }
    }

    fn set(self, k: &mut KProject, on: bool) {
        match self {
            RuleSwitch::Reorder => k.tag_reorder = on,
            RuleSwitch::SplitStrips => k.tag_split_strips = on,
            RuleSwitch::CablesSerial => k.tag_cables_serial = on,
        }
    }
}

/// Checked settings: header lines of `main.ewm`, tag profile and path rule. A wrong input is rejected as a whole.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsPlan {
    pub header: Vec<(&'static str, String)>,
    pub profile: Option<String>,
    /// own pattern of the path rule (empty = by header)
    pub pattern: Option<String>,
    pub switches: Vec<(RuleSwitch, bool)>,
}

/// Checks the pairs (key, value): `norm`, `kennzeichen` (or `bmk`), `blattzahl` (or `pages`), `optionen` (words from
/// `OPTION_WORDS`, separated by spaces or commas), `hide`, `profil` (tag letters), `muster`, `index`, `leisten`, `kabel`.
pub fn plan_settings(changes: &[(String, String)]) -> Result<SettingsPlan, String> {
    let mut plan = SettingsPlan::default();
    for (k, v) in changes {
        let v = v.trim();
        let key = k.trim().to_lowercase();
        match key.as_str() {
            "norm" => plan.header.push(("norm", v.to_string())),
            "kennzeichen" | "bmk" | "kennzeichenformat" => {
                if v.is_empty() || v.contains(char::is_whitespace) {
                    return Err(format!("Kennzeichen-Format „{v}“: Teile mit „_“ verbunden, ohne Leerzeichen (z. B. knn_pre_upr_din)."));
                }
                if !matches!(v.split('_').next(), Some("man" | "knn" | "nrm" | "bks" | "kbs")) {
                    return Err(format!("Kennzeichen-Format „{v}“ muss mit man, knn, nrm, bks oder kbs beginnen (von Hand, fortlaufend, je Anlage, nach Blatt und Pfad 101M2, nach Pfad M1012)."));
                }
                plan.header.push(("bmk", v.to_string()));
            }
            "blattzahl" | "pages" | "seiten" => match v.parse::<i64>() {
                Ok(n) if (1..=9999).contains(&n) => plan.header.push(("pages", n.to_string())),
                _ => return Err(format!("Blattzahl „{v}“: eine Zahl von 1 bis 9999.")),
            },
            "optionen" | "option" => {
                let words: Vec<String> = v.split([' ', ',', ';']).map(str::trim).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
                if let Some(bad) = words.iter().find(|w| !OPTION_WORDS.contains(&w.as_str())) {
                    return Err(format!("Option „{bad}“ gibt es nicht. Möglich: {}.", OPTION_WORDS.join(", ")));
                }
                // in the order EWF writes them
                let ordered: Vec<&str> = OPTION_WORDS.iter().copied().filter(|o| words.iter().any(|w| w == o)).collect();
                plan.header.push(("option", ordered.join(" ")));
            }
            "hide" => plan.header.push(("hide", v.to_string())),
            "muster" => {
                let val = if v == kxmodel::pathtags::DEFAULT_PATTERN { "" } else { v };
                if !val.is_empty() {
                    kxmodel::pathtags::check_pattern(val)?;
                }
                plan.pattern = Some(val.to_string());
            }
            "index" | "leisten" | "kabel" => {
                let (sw, on) = match (key.as_str(), v.to_lowercase().as_str()) {
                    ("index", "stabil") => (RuleSwitch::Reorder, false),
                    ("index", "neu") => (RuleSwitch::Reorder, true),
                    ("leisten", "ganz") => (RuleSwitch::SplitStrips, false),
                    ("leisten", "aufteilen") => (RuleSwitch::SplitStrips, true),
                    ("kabel", "pfad") => (RuleSwitch::CablesSerial, false),
                    ("kabel", "fortlaufend") => (RuleSwitch::CablesSerial, true),
                    _ => return Err(format!("„{k}={v}“ unbekannt: index=stabil|neu, leisten=ganz|aufteilen, kabel=pfad|fortlaufend.")),
                };
                plan.switches.push((sw, on));
            }
            "profil" | "kennzeichenprofil" => match Profile::ALL.iter().find(|p| p.id() == v || p.name().eq_ignore_ascii_case(v)) {
                Some(p) => plan.profile = Some(p.id().to_string()),
                None => return Err(format!("Profil „{v}“ gibt es nicht. Möglich: {}.", Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", "))),
            },
            other => return Err(format!("Einstellung „{other}“ gibt es nicht. Möglich: norm, kennzeichen, blattzahl, optionen, hide, profil, muster, index, leisten, kabel.")),
        }
    }
    Ok(plan)
}

impl SettingsPlan {
    /// A header line of `main.ewm` changes.
    pub fn header_differs(&self, p: &Project) -> bool {
        self.header.iter().any(|(k, v)| p.header(k).unwrap_or_default().trim() != v.trim())
    }

    /// The tag profile changes (in the session or in the sidecar).
    pub fn profile_differs(&self, s: &Session, kp: Option<&KProject>) -> bool {
        self.profile.as_ref().is_some_and(|id| s.tag_profile.id() != id.as_str() || kp.map(|k| k.tag_profile != *id).unwrap_or(true))
    }

    /// The path rule in the sidecar changes.
    pub fn rule_differs(&self, kp: Option<&KProject>) -> bool {
        self.pattern.as_ref().is_some_and(|p| kp.map(|k| k.tag_pattern != *p).unwrap_or(!p.is_empty())) || self.switches.iter().any(|(sw, on)| kp.map(|k| sw.get(k)).unwrap_or(false) != *on)
    }

    /// The format `bmk` is among the header lines.
    pub fn sets_format(&self) -> bool {
        self.header.iter().any(|(k, _)| *k == "bmk")
    }

    /// Writes pattern and switches of the path rule into the sidecar.
    pub fn apply_rule(&self, kp: &mut KProject) {
        if let Some(p) = &self.pattern {
            kp.tag_pattern = p.clone();
        }
        for (sw, on) in &self.switches {
            sw.set(kp, *on);
        }
    }

    /// Writes the header lines into `main.ewm`.
    pub fn apply_header(&self, p: &mut Project) {
        if let Some(h) = p.main_mut().section_mut("HEADER") {
            for (k, v) in &self.header {
                h.set(k, v);
            }
        }
        p.mark_modified();
    }

    /// Writes the plan into a kloxy project: the header record, the letter profile and the path rule, which decides the
    /// numbering kind of the record. Returns whether anything changed.
    pub fn apply_kloxy(&self, k: &mut kxkxp::store::Project) -> bool {
        let before = k.header().cloned().unwrap_or_default();
        let mut rec = before.clone();
        let mut format = rec.tag_format.clone();
        let mut path_rule = k.path_settings().cloned();
        for (key, v) in &self.header {
            match *key {
                "norm" => rec.norm = v.clone(),
                "bmk" => {
                    format = v.clone();
                    // the numbering kind switches the path rule: by path = on with the pattern of the kind
                    let on = matches!(v.split('_').next(), Some("bks" | "kbs"));
                    if on || path_rule.is_some() {
                        let mut r = path_rule.take().unwrap_or_default();
                        r.off = !on;
                        if on && self.pattern.is_none() {
                            r.pattern = kxmodel::pathtags::mode_pattern(v).filter(|p| *p != kxmodel::pathtags::DEFAULT_PATTERN).unwrap_or_default().to_string();
                        }
                        path_rule = Some(r);
                    }
                }
                "pages" => rec.max_pages = v.parse().unwrap_or(0),
                "option" => rec.options = v.split_whitespace().map(str::to_string).collect(),
                "hide" => rec.hide = v.clone(),
                _ => {}
            }
        }
        if let Some(p) = &self.pattern {
            path_rule.get_or_insert_with(|| kxkxp::file::PathTags { off: true, ..Default::default() }).pattern = p.clone();
        }
        for (sw, on) in &self.switches {
            let r = path_rule.get_or_insert_with(|| kxkxp::file::PathTags { off: true, ..Default::default() });
            match sw {
                RuleSwitch::Reorder => r.reorder = *on,
                RuleSwitch::SplitStrips => r.split_strips = *on,
                RuleSwitch::CablesSerial => r.running_cables = *on,
            }
        }
        let mut changed = false;
        if let Some(r) = path_rule {
            changed |= k.set_path_settings(r);
        }
        rec.tag_format = kloxy_format(&format, k.path_rule());
        if rec != before {
            changed |= k.set_header(Some(rec));
        }
        if let Some(id) = &self.profile {
            changed |= k.set_tag_profile(id);
        }
        changed
    }

    /// What was set, for the message.
    pub fn names(&self) -> Vec<String> {
        self.header.iter().map(|(k, v)| format!("{k} = {}", if v.is_empty() { "–" } else { v })).collect()
    }
}

/// The settings as a message.
pub fn settings_summary(s: &ProjectSettings) -> String {
    let tag = match s.tag_mode.as_str() {
        "knn" => "fortlaufend",
        "nrm" => "je Anlage",
        "bks" | "kbs" => "nach Blatt und Pfad",
        _ => "von Hand",
    };
    format!(
        "Einstellungen: Norm {}, Kennzeichen {} ({tag}), höchstes Blatt {}, Optionen {}, Buchstaben {}",
        if s.norm.is_empty() { "–" } else { &s.norm },
        s.tag_format,
        s.max_pages,
        s.options.join(" "),
        s.tag_profile
    )
}
