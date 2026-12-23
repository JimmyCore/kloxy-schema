//! Studio participants see immutable project facts. The host owns the only publication.
use super::{Project, ProjectDraft};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub struct ModulePreview {
    pub target: String,
    pub version: u32,
    /// Artifact key to the digest of only the facts it consumed.
    pub bindings: BTreeMap<String, String>,
}

pub trait StudioModule {
    fn preview(&self, project: &Project) -> Result<ModulePreview, String>;
}

impl ProjectDraft {
    /// Recompute the reviewed bindings from the staged native project before committing the directory.
    pub fn publish_modules(&self, target: &Path, participants: &[(&dyn StudioModule, ModulePreview)], allowed: impl Fn() -> bool) -> Result<PathBuf, String> {
        if participants.is_empty() {
            return Err("unsupported".into());
        }
        self.publish_to(target, false, allowed, |stage| {
            let project = Project::read(&stage.join(self.file.file_name().ok_or("Projekt fehlt.")?)).map_err(|e| e.to_string())?;
            let mut owners = std::collections::BTreeSet::new();
            for (module, reviewed) in participants {
                if reviewed.target.trim().is_empty()
                    || reviewed.version == 0
                    || !owners.insert(&reviewed.target)
                    || reviewed.bindings.is_empty()
                    || reviewed.bindings.iter().any(|(k, v)| k.trim().is_empty() || v.trim().is_empty())
                    || module.preview(&project)? != *reviewed
                {
                    return Err("Modulvorschau ungültig.".into());
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    struct Substitute {
        target: &'static str,
        delay: Option<u32>,
        direction: bool,
        fail: bool,
    }
    impl StudioModule for Substitute {
        fn preview(&self, project: &Project) -> Result<ModulePreview, String> {
            if self.fail {
                return Err("unsupported".into());
            }
            let bindings = project
                .objects()
                .data_points
                .iter()
                .map(|(id, p)| {
                    let facts = format!("{:?}:{:?}:{}", p.io, self.delay, self.direction);
                    (id.as_u32().to_string(), format!("{:x}", Sha256::digest(facts)))
                })
                .collect();
            Ok(ModulePreview { target: self.target.into(), version: 1, bindings })
        }
    }
    #[test]
    fn studio_participants_share_one_atomic_publication() {
        let _settings = crate::settings::SettingsHere::enter();
        let temp = kxtest::Temp::new("studio-contract");
        drop(crate::jobs::open_training_copy(temp.path(), "source", "h01-ch").unwrap());
        let file = temp.join("source/Project.kxp");
        let mut draft = ProjectDraft::open(&file).unwrap();
        let control = Substitute { target: "control", delay: Some(2), direction: false, fail: false };
        let hmi = Substitute { target: "hmi", delay: None, direction: false, fail: false };
        let preview = |module: &Substitute| module.preview(draft.project()).unwrap();
        let a = preview(&control);
        let b = preview(&hmi);
        assert_ne!(a, preview(&Substitute { delay: Some(3), ..control }));
        assert_ne!(a, preview(&Substitute { direction: true, ..control }));
        assert_ne!(b, preview(&Substitute { direction: true, ..hmi }));
        let (id, mut signal) = draft.project().objects().data_points.iter().find(|(_, p)| p.aggregate == "PU001").map(|(id, p)| (id, p.clone())).unwrap();
        signal.text = "Pumpe West".into();
        draft.draft.apply(&kxproject::Edit::Set(id.into(), kxproject::Object::DataPoint(signal))).unwrap();
        assert_eq!(control.preview(draft.project()).unwrap(), a);
        assert_eq!(hmi.preview(draft.project()).unwrap(), b);
        let target = temp.join("published");
        let publish = |modules: &[(&dyn StudioModule, ModulePreview)]| draft.publish_modules(&target, modules, || true);
        assert!(publish(&[]).is_err());
        let broken = Substitute { fail: true, ..hmi };
        assert!(publish(&[(&control, a), (&broken, b)]).is_err());
        assert!(!target.exists());
        let modules: [(&dyn StudioModule, ModulePreview); 2] = [(&control, control.preview(draft.project()).unwrap()), (&hmi, hmi.preview(draft.project()).unwrap())];
        assert!(draft.publish_modules(&target, &modules, || false).is_err());
        assert!(!target.exists());
        let result = publish(&modules).unwrap();
        assert_eq!(ProjectDraft::open(&result).unwrap().project(), draft.project());
        assert!(publish(&modules).is_err());
    }
}
