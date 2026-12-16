//! Own page forms: what they look like and what is kept next to them. The EWF form file is drawn from this by
//! `kxadapter::ewf::formbuild`.
//!
//! * **Frame** after ISO 5457: page edge and drawing area, the field division between them. At the top per path the field
//!   "page.path" (`Pge_path`, e.g. `101.3`): exactly as a reference `/101.3` names the place. At the bottom the path number,
//!   left and right the rows A–F.
//! * **Title block** after ISO 7200 in three variants ([`TitleStyle`]): project, page title, `=plant`, `+location`, date,
//!   index, page with previous and next, company logo, change table (the revisions write into it).
//! * Paper, frame and origin as in the usual A3 forms (1680 × 1188): when swapping, the content stays in
//!   its place. Paths either 1–8 (width 200) or 0–9 (width 160).
//! * Font Helvetica (present on every system and in the PDF), sizes after ISO 3098 (1 mm = 4 units).

/// What the title block looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TitleStyle {
    /// Full width at the bottom, two rows high: familiar, much room for texts.
    Band,
    /// Compact block at the bottom right (ISO 7200), change table above: the drawing area reaches down on the left.
    Block,
    /// Narrow footer over the whole width: largest drawing area; the changes stand on the change page.
    Leiste,
}

impl TitleStyle {
    pub const ALL: [TitleStyle; 3] = [TitleStyle::Band, TitleStyle::Block, TitleStyle::Leiste];

    pub fn name(self) -> &'static str {
        match self {
            TitleStyle::Band => "Band",
            TitleStyle::Block => "Block",
            TitleStyle::Leiste => "Leiste",
        }
    }
}

/// Pfadeinteilung eines A3-Blatts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Division {
    /// Paths 1–8, 200 wide each (like most existing pages).
    Eight,
    /// Pfade 0–9, je 160 breit (neue Projekte).
    Ten,
}

impl Division {
    /// (x of path 0, width, first path, count)
    pub fn grid(self) -> (f64, f64, i64, i64) {
        match self {
            Division::Eight => (-160.0, 200.0, 1, 8),
            Division::Ten => (40.0, 160.0, 0, 10),
        }
    }
}

/// A form: variant of the title block and path division.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FormSpec {
    pub title: TitleStyle,
    pub division: Division,
}

impl FormSpec {
    /// Dateiname, z.B. „kloxy.ai A3 Band 0-9.ewp“.
    pub fn file_name(&self) -> String {
        let d = match self.division {
            Division::Eight => "1-8",
            Division::Ten => "0-9",
        };
        format!("kloxy.ai A3 {} {d}.ewp", self.title.name())
    }
}

/// The paper of a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    A3Landscape,
    A4Portrait,
}

impl Paper {
    pub const ALL: [Paper; 2] = [Paper::A3Landscape, Paper::A4Portrait];

    pub fn name(self) -> &'static str {
        match self {
            Paper::A3Landscape => "A3 quer",
            Paper::A4Portrait => "A4 hoch",
        }
    }

    /// Width and height in the units of a sheet (4 per mm).
    pub fn size(self) -> (f64, f64) {
        match self {
            Paper::A3Landscape => (1680.0, 1188.0),
            Paper::A4Portrait => (840.0, 1188.0),
        }
    }

    pub fn format(self) -> &'static str {
        match self {
            Paper::A3Landscape => "A3_quer",
            Paper::A4Portrait => "A4_hoch",
        }
    }
}

/// A form to start from: paper, title block and paths (numbered from `first`, 0 or 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Preset {
    pub paper: Paper,
    pub title: TitleStyle,
    pub first: i64,
    pub count: i64,
}

impl From<FormSpec> for Preset {
    fn from(f: FormSpec) -> Preset {
        let (_, _, first, count) = f.division.grid();
        Preset { paper: Paper::A3Landscape, title: f.title, first, count }
    }
}

/// The file name of a preset form: «kloxy.ai A4 hoch Block 0-3.ewp».
pub fn preset_file_name(p: &Preset) -> String {
    format!("kloxy.ai {} {} {}-{}.ewp", p.paper.name(), p.title.name(), p.first, p.first + p.count - 1)
}

/// A list area of a form and the lists it is for (by the id of their definition); for none, it is for every list.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AreaFor {
    pub area: kxmodel::form::layout::ListArea,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lists: Vec<String>,
}

/// What a form file cannot hold, kept next to it (`<form>.kxform.json`): its list areas.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FormExtras {
    #[serde(default)]
    pub list_areas: Vec<AreaFor>,
}

impl FormExtras {
    /// The file next to the form `form`.
    pub fn path(form: &std::path::Path) -> std::path::PathBuf {
        form.with_extension("kxform.json")
    }

    /// What is kept next to the form `form`; nothing when there is no file.
    pub fn load(form: &std::path::Path) -> Result<FormExtras, String> {
        let p = Self::path(form);
        match std::fs::read_to_string(&p) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{}: {e}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(FormExtras::default()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }

    /// Writes it next to the form `form`; without list areas the file goes.
    pub fn save(&self, form: &std::path::Path) -> Result<(), String> {
        let p = Self::path(form);
        if self.list_areas.is_empty() {
            return match std::fs::remove_file(&p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", p.display())),
                _ => Ok(()),
            };
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// The area list `list` is laid out in: the first one for it, else the first one for every list.
    pub fn area_for(&self, list: &str) -> Option<kxmodel::form::layout::ListArea> {
        let bound = self.list_areas.iter().find(|a| a.lists.iter().any(|l| l == list));
        bound.or_else(|| self.list_areas.iter().find(|a| a.lists.is_empty())).map(|a| a.area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_takes_the_area_bound_to_it_else_the_one_for_every_list() {
        use kxmodel::form::layout::ListArea;
        let area = |x: f64| ListArea { rect: [x, 100.0, x + 500.0, 1000.0], header_size: 10.0, size: 9.0, header_gap: 20.0, row_height: 12.5 };
        let extras = FormExtras { list_areas: vec![AreaFor { area: area(60.0), lists: vec![] }, AreaFor { area: area(800.0), lists: vec!["klemmen".into()] }] };
        assert_eq!(extras.area_for("klemmen"), Some(area(800.0)));
        assert_eq!(extras.area_for("kabel"), Some(area(60.0)));
        assert_eq!(FormExtras::default().area_for("kabel"), None);
        let dir = std::env::temp_dir().join(format!("kx-extras-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let form = dir.join("F.ewp");
        extras.save(&form).unwrap();
        assert_eq!(FormExtras::path(&form), dir.join("F.kxform.json"));
        assert_eq!(FormExtras::load(&form).unwrap(), extras);
        FormExtras::default().save(&form).unwrap();
        assert!(!FormExtras::path(&form).exists(), "without areas the file goes");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
