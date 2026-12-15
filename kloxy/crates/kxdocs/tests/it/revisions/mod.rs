mod folder;
mod release;
mod view;

/// A small schematic folder (project file, devices, two sheets) in its own temp folder.
pub struct Schematic {
    _temp: kxtest::Temp,
    dir: std::path::PathBuf,
}

impl Schematic {
    pub fn new(tag: &str) -> Schematic {
        let temp = kxtest::Temp::new(tag);
        let dir = temp.join("Halle");
        std::fs::create_dir_all(dir.join("sheets")).unwrap();
        std::fs::write(dir.join("project.json"), br#"{"name":"Halle"}"#).unwrap();
        std::fs::write(dir.join("devices.jsonl"), b"{\"id\":1}\n{\"id\":2}\n").unwrap();
        std::fs::write(dir.join("sheets/101.jsonl"), b"{\"line\":1}\n").unwrap();
        std::fs::write(dir.join("sheets/102.jsonl"), b"{\"line\":2}\n").unwrap();
        Schematic { _temp: temp, dir }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.dir
    }
}
