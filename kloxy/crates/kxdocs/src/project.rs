//! Project data, settings, company profile and translation tables: what the dialogs „Projektdaten“, „Einstellungen“,
//! „Firmenprofil“ and „Übersetzen“ read, and the checked plans they apply. Works on a `Session`, the sidecar
//! (`KProject`) and folders; undo steps, the tag rule and saving the sidecar are the caller's.

use kxewf::draw::{Item, Prim};
use kxewf::project::Project;
use kxewf::session::designation::Profile;
use kxewf::session::tables::Translation;
use kxewf::session::Session;
use kxsdk::project::sidecar::{sidecar_path, Attribute, KProject, Target, HEADER_NAMES};
use kxsdk::standard::company::CompanyProfile;
use serde::Serialize;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ project data

/// A free form field of the sheet that an attribute can have as its target.
#[derive(Serialize, Clone, Debug)]
pub struct FieldChoice {
    pub rect: [f64; 4],
    pub label: String,
    pub text: String,
    /// label for the choice, e.g. „Feld neben „Bearb.“ (424/105)“
    pub describe: String,
}

/// What the dialog „Projektdaten“ needs.
#[derive(Serialize, Clone, Debug)]
pub struct ProjectData {
    /// project (.ewf) with a project header, otherwise a single sheet (then there are no targets „Projektkopf“)
    pub is_project: bool,
    /// path of the file `<name>.schemagpt.json`
    pub sidecar: Option<String>,
    /// the file exists (otherwise these are the defaults, saved on the first apply)
    pub saved: bool,
    /// project header (Pro_0 … Pro_2) as in the schema
    pub header: [String; 3],
    pub header_names: Vec<String>,
    pub attributes: Vec<Attribute>,
    /// target per attribute as text
    pub target_texts: Vec<String>,
    /// free form fields of the current sheet (choice for „Ziel im Schema“)
    pub fields: Vec<FieldChoice>,
    /// notes, e.g. two attributes with the same field
    pub warnings: Vec<String>,
}

fn header_names() -> Vec<String> {
    HEADER_NAMES.iter().map(|s| s.to_string()).collect()
}

fn duplicate_targets(attrs: &[Attribute]) -> Vec<String> {
    let mut seen: Vec<[f64; 4]> = Vec::new();
    let mut out = Vec::new();
    for a in attrs {
        if let Target::Field { rect, .. } = &a.target {
            if seen.iter().any(|r| kxewf::session::same_rect(r, rect)) {
                out.push(format!("„{}“ hat dasselbe Feld wie ein anderes Attribut.", a.label));
            }
            seen.push(*rect);
        }
    }
    out
}

fn alias_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "nummer" | "projektnr" | "projektnummer" => "projektnummer",
        "name" | "projekt" | "projektname" => "projektname",
        "zusatz" | "web" => "zusatz / web",
        "geprüft" | "geprueft" | "prüfer" | "pruefer" => "geprüft",
        _ => return None,
    })
}

/// The attribute named by `key`: its label (case ignored, a beginning is enough) or a short name (`nummer`, `name`, `web`).
pub fn find_attr(attrs: &[Attribute], key: &str) -> Option<usize> {
    let k = key.trim().to_lowercase();
    let want = alias_label(&k).unwrap_or(k.as_str()).to_string();
    attrs.iter().position(|a| a.label.trim().to_lowercase() == want).or_else(|| attrs.iter().position(|a| a.label.trim().to_lowercase().starts_with(&want)))
}

/// Attributes of the project: those of the sidecar, otherwise the defaults filled from the schema.
pub fn attributes(s: &Session, kp: Option<&KProject>) -> Vec<Attribute> {
    match kp {
        Some(k) => k.attributes.clone(),
        None => KProject::defaults(s, s.page_nums().first().copied().unwrap_or(0)).attributes,
    }
}

/// Project data for the dialog. `schema`: path of the open file; `page`: sheet for the free fields (0 = the first).
pub fn project_data(s: Option<&Session>, kp: Option<&KProject>, schema: Option<&Path>, page: i64) -> ProjectData {
    let Some(s) = s else {
        return ProjectData {
            is_project: false,
            sidecar: None,
            saved: false,
            header: Default::default(),
            header_names: header_names(),
            attributes: vec![],
            target_texts: vec![],
            fields: vec![],
            warnings: vec![],
        };
    };
    let sidecar = schema.map(sidecar_path);
    let attributes = attributes(s, kp);
    let page = if page > 0 { page } else { s.page_nums().first().copied().unwrap_or(0) };
    let fields: Vec<FieldChoice> = s
        .free_fields(page)
        .into_iter()
        .map(|f| {
            let t = Target::Field { rect: f.rect, label: f.label.clone() };
            let describe = if f.text.is_empty() { t.describe() } else { format!("{}  = „{}“", t.describe(), f.text) };
            FieldChoice { rect: f.rect, label: f.label, text: f.text, describe }
        })
        .collect();
    ProjectData {
        is_project: s.project().is_some(),
        saved: sidecar.as_ref().map(|p| p.is_file()).unwrap_or(false),
        sidecar: sidecar.map(|p| p.display().to_string()),
        header: s.project_header(),
        header_names: header_names(),
        target_texts: attributes.iter().map(|a| a.target.describe()).collect(),
        warnings: duplicate_targets(&attributes),
        attributes,
        fields,
    }
}

/// Targets the attributes may have: the project header only in projects, and only its three texts.
pub fn check_targets(is_project: bool, attrs: &[Attribute]) -> Result<(), String> {
    if !is_project {
        if let Some(a) = attrs.iter().find(|a| matches!(a.target, Target::Header(_))) {
            return Err(format!("„{}“: den Projektkopf gibt es nur in Projekten (.ewf).", a.label));
        }
    }
    if let Some(a) = attrs.iter().find(|a| matches!(&a.target, Target::Header(i) if *i >= HEADER_NAMES.len())) {
        return Err(format!("„{}“: der Projektkopf hat nur drei Texte.", a.label));
    }
    Ok(())
}

/// Attributes as a message line: „label = value; …“ (empty values as „–“).
pub fn attribute_list(attrs: &[Attribute]) -> String {
    attrs.iter().map(|a| format!("{} = {}", a.label, if a.value.trim().is_empty() { "–" } else { a.value.trim() })).collect::<Vec<_>>().join("; ")
}

// ------------------------------------------------------------------ company profile

/// The profile of a company folder and whether it exists there (otherwise the defaults).
pub fn load_company(dir: &Path) -> (CompanyProfile, bool) {
    match CompanyProfile::load(dir) {
        Some(p) => (p, true),
        None => (CompanyProfile::default(), false),
    }
}

/// Saves the profile in the company folder.
pub fn save_company(profile: &CompanyProfile, dir: &Path) -> Result<(), String> {
    profile.save(dir).map_err(|e| format!("Firmenprofil konnte nicht gespeichert werden ({}): {e}", dir.display()))
}

/// Copies a PNG as `Logo.png` into the company folder. Returns the file name.
pub fn copy_logo(png: &Path, dir: &Path) -> Result<String, String> {
    let data = std::fs::read(png).map_err(|e| format!("{}: {e}", png.display()))?;
    kxewf::image::decode_png(&data).map_err(|e| format!("Bild kann nicht gelesen werden: {e}"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    std::fs::write(dir.join("Logo.png"), data).map_err(|e| format!("Logo konnte nicht kopiert werden: {e}"))?;
    Ok("Logo.png".into())
}

/// Copies a PNG as the company logo and enters it in the profile. Returns the file name.
pub fn set_logo(png: &Path, dir: &Path) -> Result<String, String> {
    let name = copy_logo(png, dir)?;
    let (mut p, _) = load_company(dir);
    p.logo_image = Some(name.clone());
    p.save(dir).map_err(|e| format!("Firmenprofil konnte nicht gespeichert werden: {e}"))?;
    Ok(name)
}

/// The profile as a message: texts and logo.
pub fn company_summary(cp: &CompanyProfile, dir: &Path) -> String {
    let logo = match (&cp.logo_image, cp.logo_lines.is_empty()) {
        (Some(f), _) => format!("Logo: Bild {f}"),
        (None, false) => format!("Logo: Text „{}“", cp.logo_lines.join(" / ")),
        (None, true) => "Logo: das des Schemas".to_string(),
    };
    format!("Firmenprofil ({}): {}; {logo}", dir.display(), attribute_list(&cp.attributes))
}

// ------------------------------------------------------------------ settings (main.ewm)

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
                let val = if v == kxewf::session::pathtags::DEFAULT_PATTERN { "" } else { v };
                if !val.is_empty() {
                    kxewf::session::pathtags::check_pattern(val)?;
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

// ------------------------------------------------------------------ translation tables

/// A translation table `Texte_xx.txt`.
#[derive(Serialize, Clone, Debug)]
pub struct TransTable {
    /// short name from the file name: `en` for `Texte_en.txt`
    pub id: String,
    pub path: String,
    /// language as the file says, e.g. „Englisch“
    pub language: String,
    pub entries: usize,
}

/// Result of „Im Schema ersetzen“ for the dialog.
#[derive(Serialize, Clone, Debug)]
pub struct TransResult {
    pub replaced: usize,
    pub unknown: usize,
    /// the first unknown texts
    pub unknown_sample: Vec<String>,
}

impl TransResult {
    pub fn new(replaced: usize, unknown: Vec<String>) -> Self {
        TransResult { replaced, unknown: unknown.len(), unknown_sample: unknown.into_iter().take(5).collect() }
    }
}

fn table_of(path: &Path) -> Option<TransTable> {
    let t = Translation::load(path).ok()?;
    let name = path.file_stem()?.to_string_lossy().to_string();
    Some(TransTable { id: name.strip_prefix("Texte_").unwrap_or(&name).to_string(), path: path.display().to_string(), language: t.language.clone(), entries: t.pairs.len() })
}

/// Folders to search for tables: the company folder and the package folders above the symbol library.
pub fn table_roots(company: &Path, library: Option<&Path>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = vec![company.to_path_buf()];
    if let Some(lib) = library {
        for anc in lib.ancestors().take(4) {
            roots.push(anc.join("MacSchema_Package"));
            roots.push(anc.join("MacSchema_Package").join("MacSchema_Pro"));
        }
    }
    roots
}

/// All tables `Texte_*.txt` in the folders, sorted by path.
pub fn tables_in(roots: &[PathBuf]) -> Vec<TransTable> {
    let mut files: Vec<PathBuf> = Vec::new();
    for r in roots {
        if let Ok(rd) = std::fs::read_dir(r) {
            for e in rd.flatten() {
                let p = e.path();
                let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if n.starts_with("Texte_") && n.ends_with(".txt") && !files.contains(&p) {
                    files.push(p);
                }
            }
        }
    }
    files.sort();
    files.iter().filter_map(|p| table_of(p)).collect()
}

/// The table for an input: a file `path` the caller allows, otherwise by short name (`en`), file name or language.
pub fn find_table(query: &str, path: Option<&Path>, tables: &[TransTable]) -> Result<(TransTable, Translation), String> {
    let q = query.trim();
    let path = match path {
        Some(p) => p.to_path_buf(),
        None => {
            let ql = q.to_lowercase();
            let hit = tables
                .iter()
                .find(|t| t.id.to_lowercase() == ql || t.language.to_lowercase() == ql || Path::new(&t.path).file_name().map(|n| n.to_string_lossy().to_lowercase() == ql).unwrap_or(false));
            match hit {
                Some(t) => PathBuf::from(&t.path),
                None => {
                    let names: Vec<String> = tables.iter().map(|t| format!("{} ({})", t.id, t.language)).collect();
                    return Err(format!("Keine Übersetzungstabelle „{q}“. Vorhanden: {}.", if names.is_empty() { "keine".to_string() } else { names.join(", ") }));
                }
            }
        }
    };
    let t = Translation::load(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let info = table_of(&path).ok_or_else(|| format!("{}: nicht lesbar", path.display()))?;
    Ok((info, t))
}

/// Draw items with the texts the table knows translated (for a translated PDF; the schema stays as it is).
pub fn translated_items(items: &[Item], table: &Translation) -> Vec<Item> {
    items
        .iter()
        .cloned()
        .map(|mut it| {
            if let Prim::Text { text, .. } = &mut it.prim {
                if let Some(t) = table.get(&text.replace('\n', " ")) {
                    *text = t.to_string();
                }
            }
            it
        })
        .collect()
}
