//! Company block order and revisions. Reading a new company never writes to disk.
use kxproject::functions::Block;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Library {
    pub version: u32,
    pub blocks: Vec<Block>,
    #[serde(default = "lists")]
    pub lists: Vec<FunctionList>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FunctionList {
    pub title: String,
    pub kinds: Vec<kxproject::functions::Kind>,
}

fn lists() -> Vec<FunctionList> {
    use kxproject::functions::Kind::*;
    vec![
        FunctionList { title: "GA-Funktionen · VDI 3814".into(), kinds: vec![Mode, Interlock, Alarm, Setpoint, Loop, Schedule] },
        FunctionList { title: "Automationsfunktionen · ISO 16484-3".into(), kinds: vec![Interlock, Loop, Setpoint, Schedule, Mode, Alarm] },
        FunctionList { title: "Alarme und Verriegelungen".into(), kinds: vec![Alarm, Interlock] },
    ]
}

pub trait BlockRepository {
    fn load(&self) -> Result<Library, String>;
    fn save(&self, draft: Library) -> Result<Library, String>;
}

pub struct Folder<'a>(pub &'a Path);

impl Default for Library {
    fn default() -> Self {
        let blocks = [
            ("plant", "Anlage", "", "Anlage {{plant.code}} – {{plant.name}}"),
            ("heating", "Heizung · Umwälzpumpe", "pump", "Die Pumpe {{aggregate.tag}} gehört zur Anlage {{plant.code}}."),
            ("ventilation", "Lüftung · Ventilator", "fan", "Ventilator {{aggregate.tag}} der Anlage {{plant.code}}."),
            ("lighting", "Beleuchtung · Lichtgruppe", "light", "Lichtgruppe {{aggregate.tag}} der Anlage {{plant.code}}."),
        ]
        .into_iter()
        .map(|(key, title, role, text)| Block { key: key.into(), title: title.into(), role: role.into(), text: text.into(), version: 1, ..Default::default() })
        .collect();
        Self { version: 0, blocks, lists: lists() }
    }
}

impl BlockRepository for Folder<'_> {
    fn load(&self) -> Result<Library, String> {
        match std::fs::read(self.0.join("blocks.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("Bausteine nicht lesbar: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Library::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn save(&self, mut draft: Library) -> Result<Library, String> {
        let _lock = kxcatalog::store::lock_directory(self.0).map_err(|e| e.to_string())?;
        let old = self.load()?;
        if old.version != draft.version {
            return Err("Bausteine wurden geändert. Bitte neu laden.".into());
        }
        let mut keys = std::collections::BTreeSet::new();
        for b in &mut draft.blocks {
            if b.key.is_empty() || !b.key.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) || !keys.insert(b.key.clone()) || b.title.trim().is_empty() || b.text.trim().is_empty() {
                return Err("Jeder Baustein braucht einen eindeutigen Schlüssel, einen Titel und Text.".into());
            }
            b.version = match old.blocks.iter().find(|x| x.key == b.key) {
                Some(prev) => {
                    b.version = prev.version;
                    prev.version.checked_add(u32::from(prev != b)).ok_or("Versionsgrenze erreicht.")?
                }
                None => 1,
            };
        }
        draft.version = old.version.checked_add(1).ok_or("Versionsgrenze erreicht.")?;
        let tmp = self.0.join("blocks.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&draft).map_err(|e| e.to_string())?).and_then(|()| std::fs::rename(tmp, self.0.join("blocks.json"))).map_err(|e| e.to_string())?;
        Ok(draft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn competing_editors_cannot_silently_overwrite_a_company_block() {
        let t = kxtest::Temp::new("blocks");
        let repo = Folder(t.path());
        let original = repo.load().unwrap();
        let mut edit = original.clone();
        edit.blocks[1].text = "Andere Pumpe".into();
        repo.save(edit).unwrap();
        assert!(repo.save(original).is_err());
        let stored = repo.load().unwrap();
        assert_eq!(stored.blocks[1].version, 2);
        assert_eq!(stored.blocks[0].version, 1);
    }
}
