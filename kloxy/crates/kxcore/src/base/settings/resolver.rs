//! Resolve a setting through its layers without accessing their storage.
//!
//! Default, then the company, then the project. A setting of the user scope has its own layer only. The company may
//! lock a value: a locked value wins over the project.

use serde::Serialize;

/// The layer a value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    StandardProfile,
    ClientProfile,
    /// the program
    Default,
    /// the user's own file
    User,
    Company,
    Project,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ResolvedValue<T> {
    pub value: T,
    pub origin: Origin,
    /// the company fixed the value: a project cannot change it
    pub locked: bool,
}

pub(super) struct CompanyValue<T> {
    pub value: T,
    pub locked: bool,
}

pub(super) fn resolve<T>(default: T, company: Option<CompanyValue<T>>, project: Option<T>) -> ResolvedValue<T> {
    let inherited = match company {
        Some(c) => ResolvedValue { value: c.value, origin: Origin::Company, locked: c.locked },
        None => ResolvedValue { value: default, origin: Origin::Default, locked: false },
    };
    if inherited.locked {
        return inherited;
    }
    match project {
        Some(value) => ResolvedValue { value, origin: Origin::Project, locked: false },
        None => inherited,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_tracks_explicit_values_even_when_they_equal_the_default() {
        let company = || Some(CompanyValue { value: false, locked: false });
        assert_eq!(resolve(false, None, None).origin, Origin::Default);
        assert_eq!(resolve(false, company(), None).origin, Origin::Company);
        assert_eq!(resolve(false, company(), Some(false)).origin, Origin::Project);
        assert_eq!(resolve(false, None, Some(true)), ResolvedValue { value: true, origin: Origin::Project, locked: false });
    }

    #[test]
    fn a_company_lock_masks_an_existing_project_override() {
        let locked = Some(CompanyValue { value: false, locked: true });
        assert_eq!(resolve(true, locked, Some(true)), ResolvedValue { value: false, origin: Origin::Company, locked: true });
    }
}
