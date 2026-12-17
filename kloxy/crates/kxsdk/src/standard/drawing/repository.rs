use super::{Change, Standard};
use std::io;
use std::path::Path;

pub struct Revision<'a> {
    pub expected: u32,
    pub note: &'a str,
    pub date: &'a str,
    pub author: &'a str,
    pub changes: Vec<Change>,
}

pub trait StandardRepository {
    fn load(&self) -> io::Result<Option<Standard>>;
    fn save(&self, standard: &mut Standard, revision: Revision<'_>) -> io::Result<u32>;
}

pub struct CompanyFolder<'a>(pub &'a Path);

impl StandardRepository for CompanyFolder<'_> {
    fn load(&self) -> io::Result<Option<Standard>> {
        Standard::read_file(self.0)
    }

    fn save(&self, standard: &mut Standard, revision: Revision<'_>) -> io::Result<u32> {
        let mut candidate = standard.clone();
        let version = candidate.write_revision(self.0, revision)?;
        *standard = candidate;
        Ok(version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_edit_keeps_both_the_draft_and_the_saved_standard() {
        let t = kxtest::Temp::new("standard-repository");
        let repo: &dyn StandardRepository = &CompanyFolder(t.path());
        let revision = || Revision { expected: 0, note: "test", author: "A", date: "2026-01-01", changes: Vec::new() };
        let mut draft = Standard::default();
        let mut first = draft.clone();
        assert_eq!(repo.save(&mut first, revision()).unwrap(), 1);
        assert!(repo.save(&mut draft, revision()).is_err());
        assert_eq!(draft.version, 0);
        assert_eq!(repo.load().unwrap().unwrap().version, 1);
    }
}
