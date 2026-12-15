//! EWF behind the adapter interface.

use super::{to_ewf, to_kloxy};
use crate::{Adapter, Basis, Capability, Converted, Format, Report};
use kxewf::session::Session;
use kxkxp::file::{ProjectData, SheetFile};
use std::path::Path;

/// MacSchema projects.
#[derive(Clone, Copy, Debug, Default)]
pub struct EwfAdapter;

impl Adapter for EwfAdapter {
    fn format(&self) -> Format {
        Format { name: "EWF", extension: "ewf" }
    }

    fn holds(&self) -> &'static [Capability] {
        &[Capability::Sheets, Capability::Devices, Capability::Symbols, Capability::Forms, Capability::ProjectTexts, Capability::TagRules]
    }

    fn read(&self, path: &Path) -> Result<Converted, String> {
        let mut s = Session::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(to_kloxy(&mut s))
    }

    fn write(&self, data: &ProjectData, sheets: &[SheetFile], target: &Path, basis: &Basis) -> Result<Report, String> {
        let template = basis.template.as_deref().ok_or("Zum Schreiben von EWF braucht es ein bestehendes EWF-Schema als Schemavorlage.")?;
        let form = basis.form.as_deref().ok_or("Zum Schreiben von EWF braucht es ein Formular.")?;
        to_ewf(data, sheets, template, form, target).map(|(_, report)| report)
    }
}
