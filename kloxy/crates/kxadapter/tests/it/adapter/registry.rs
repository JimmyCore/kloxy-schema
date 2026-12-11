use kxadapter::{Adapter, Basis, Capability, Converted, Format, Registry, Report};
use kxkxp::file::{ProjectData, SheetFile};
use std::path::Path;

#[test]
fn the_standard_registry_finds_ewf_by_extension_in_any_case() {
    let r = Registry::standard();
    for name in ["Halle.ewf", "dir/Halle.EWF", "C:/x/y.Ewf"] {
        assert_eq!(r.find(Path::new(name)).map(|a| a.format().name), Some("EWF"), "{name}");
    }
    assert!(r.find(Path::new("Halle.kxs")).is_none());
    assert!(r.find(Path::new("Halle")).is_none());
    assert_eq!(r.all().count(), 1);
}

/// A format that only exists to show that a second adapter is one registration.
struct Other;

impl Adapter for Other {
    fn format(&self) -> Format {
        Format { name: "Other", extension: "oth" }
    }
    fn holds(&self) -> &'static [Capability] {
        &[Capability::Sheets]
    }
    fn read(&self, _: &Path) -> Result<Converted, String> {
        Err("not readable".into())
    }
    fn write(&self, _: &ProjectData, _: &[SheetFile], _: &Path, _: &Basis) -> Result<Report, String> {
        Err("not writable".into())
    }
}

#[test]
fn another_adapter_is_found_by_its_own_extension() {
    let r = Registry::standard().with(Other);
    assert_eq!(r.find(Path::new("a.oth")).map(|a| a.format().extension), Some("oth"));
    assert_eq!(r.find(Path::new("a.ewf")).map(|a| a.format().extension), Some("ewf"));
    assert_eq!(r.all().count(), 2);
}
