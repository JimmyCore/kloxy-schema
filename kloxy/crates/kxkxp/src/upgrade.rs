//! Opening a project of an older version of the format: what changed since is brought up to date in memory; the next
//! save writes it. This crate knows no other format, so what needs a foreign format to read (the EWF symbol files of
//! version 1) takes the reader as an argument.

use crate::file::{ProjectData, VERSION};
use kxmodel::symbol::SymbolDefinition;

/// What upgrading a project did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Upgraded {
    /// symbol rows that now hold a definition
    pub symbols: usize,
    /// symbols that stay as the EWF file they were, with the reason
    pub kept: Vec<(String, String)>,
}

/// Brings `data` to the current version: every symbol row of version 1 (an EWF symbol file) becomes a definition, read by
/// `convert`. A row `convert` refuses stays as it is and is named in the result. Nothing changes for a project that is
/// up to date.
pub fn upgrade(data: &mut ProjectData, convert: &dyn Fn(&[u8]) -> Result<SymbolDefinition, String>) -> Upgraded {
    let mut done = Upgraded::default();
    if data.project.version >= VERSION {
        return done;
    }
    for row in data.symbols.iter_mut().filter(|r| r.definition.is_none()) {
        let Some(bytes) = row.ewf_bytes() else { continue };
        match convert(&bytes) {
            Ok(def) => {
                row.definition = Some(def);
                row.format.clear();
                row.body.clear();
                done.symbols += 1;
            }
            Err(why) => done.kept.push((row.name.clone(), why)),
        }
    }
    data.project.version = VERSION;
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::{ProjectFile, SymbolRec};

    fn data(version: u32) -> ProjectData {
        let project = ProjectFile {
            format: crate::file::FORMAT.into(),
            version,
            name: "p".into(),
            next_sheet: 1,
            next_placement: 1,
            next_device: 1,
            next_potential: 1,
            sheets: vec![],
            tag_rule: Default::default(),
            path_tags: None,
            texts: Default::default(),
            levels: Default::default(),
        };
        ProjectData {
            project,
            devices: vec![],
            placements: vec![],
            potentials: vec![],
            symbols: vec![SymbolRec::ewf("A", None, b"ok"), SymbolRec::ewf("B", Some("Lib".into()), b"bad")],
            forms: vec![],
        }
    }

    fn convert(bytes: &[u8]) -> Result<SymbolDefinition, String> {
        if bytes == b"ok" {
            Ok(SymbolDefinition { id: "A".into(), ..Default::default() })
        } else {
            Err("kein Symbol".into())
        }
    }

    #[test]
    fn version_one_symbol_files_become_definitions_and_what_cannot_stays() {
        let mut d = data(1);
        let up = upgrade(&mut d, &convert);
        assert_eq!((up.symbols, up.kept.clone()), (1, vec![("B".to_string(), "kein Symbol".to_string())]));
        assert_eq!(d.project.version, VERSION);
        assert!(d.symbols[0].definition.is_some() && d.symbols[0].body.is_empty());
        assert!(d.symbols[1].definition.is_none() && d.symbols[1].definition().is_some(), "the old row is still read");
    }

    #[test]
    fn a_project_that_is_up_to_date_is_left_alone() {
        let mut d = data(VERSION);
        assert_eq!(upgrade(&mut d, &convert), Upgraded::default());
        assert!(d.symbols.iter().all(|r| r.definition.is_none()));
    }
}
