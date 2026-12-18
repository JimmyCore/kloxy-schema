//! An independent book with the drawing conventions of an optional native template.
use super::Project;
use crate::file::*;
use crate::Folder;
use std::path::Path;

impl Project {
    /// Current books open without any decoder. Only older definitions need a compatibility reader.
    pub fn open_native(dir: &Path, decode: &dyn Fn(&[u8]) -> Result<kxmodel::symbol::SymbolDefinition, String>) -> Result<Self, String> {
        let mut folder = Folder::open(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        crate::upgrade::symbols_of_v2(&mut folder.data, decode);
        crate::upgrade::locks_of_v3(&mut folder.data);
        let mut book = Self::new(folder);
        book.load_all().map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(book)
    }

    pub fn create_native(target: &Path, name: &str, title: &str, template: Option<&Path>) -> Result<(), String> {
        let mut project = ProjectFile {
            format: FORMAT.into(),
            version: VERSION,
            name: name.into(),
            next_sheet: 1,
            next_placement: 1,
            next_device: 1,
            next_potential: 1,
            sheets: vec![],
            tag_rule: Default::default(),
            path_tags: None,
            texts: [name.into(), String::new(), String::new()],
            levels: Default::default(),
            tag_profile: String::new(),
            attributes: None,
            received: None,
            logo: None,
            plc: None,
            generated: None,
            tables: Default::default(),
            cabinets: None,
            header: None,
            settings: Default::default(),
        };
        let mut forms = Vec::new();
        let mut items = Vec::new();
        let mut head = SheetHead {
            id: 1,
            number: 1,
            next_id: 1,
            header: Header { number: "1".into(), format: "A3".into(), paper: [0., 0., 1190., 842.], frame: [20., 20., 1150., 800.], paths: [-160., 800., 200., 0.], zero: [40., 40.], grid_pt: 10. },
            kind: Known { value: SheetKind::Electrical, origin: Origin::Estimated },
            terminal_line_pt: None,
            bands: None,
            wire_origin: Origin::Rule,
            plant: String::new(),
            place: String::new(),
            title: title.into(),
            index: "-".into(),
            created: kxmodel::form::today(),
            form: None,
            order: vec![],
        };
        if let Some(path) = template {
            let mut source = Folder::open(path).map_err(|e| e.to_string())?;
            let id = source.data.project.sheets.first().ok_or("Die Vorlage hat kein Blatt.")?.id;
            let first = source.sheet(id).map_err(|e| e.to_string())?;
            head.header = first.head.header.clone();
            head.header.number = "1".into();
            head.kind = first.head.kind.clone();
            head.bands = first.head.bands.clone();
            head.form = first.head.form.clone();
            if let Some(key) = &head.form {
                for item in &first.items {
                    if let Item::Form { .. } = item {
                        let mut part = item.clone();
                        if let Item::Form { form: FormKind::Field(_), text, .. } = &mut part {
                            *text = None;
                        }
                        super::clip::set_id(&mut part, head.next_id);
                        head.order.push(head.next_id);
                        head.next_id += 1;
                        items.push(part);
                    }
                }
                forms.push(source.data.forms.into_iter().find(|f| f.name == *key).ok_or("Das Formular der Vorlage fehlt.")?);
            }
            let defaults = source.data.project;
            project.tag_rule = defaults.tag_rule;
            project.tag_profile = defaults.tag_profile;
            project.path_tags = defaults.path_tags;
            project.logo = defaults.logo;
            project.settings = defaults.settings;
        }
        let data = ProjectData {
            project,
            forms,
            devices: vec![],
            cables: vec![],
            placements: vec![],
            potentials: vec![],
            symbols: vec![],
            plant: Default::default(),
            checks: Default::default(),
            objects: String::new(),
        };
        let mut book = Self::new(Folder::create(target, data));
        book.insert_sheet(SheetFile { head, items }).map_err(String::from)?;
        std::fs::create_dir(target).map_err(|e| format!("{}: {e}", target.display()))?;
        book.folder.save().map_err(|e| e.to_string())?;
        Ok(())
    }
}
