//! The plant model between the two stores. A kloxy project keeps it in `plant.json`, an EWF project in its sidecar
//! `<Name>.kx.json`; the records name symbols and devices by id, so writing them for EWF means translating those ids
//! (and the sheet numbers) to the ones the EWF project has. A record whose symbol the EWF project does not have is not
//! written and goes on the list of what EWF does not keep.

use super::loss::{Loss, LossKind};
use kxewf::session::Session;
use kxmodel::{DeviceId, PlacementId, PlantModel};
use kxsdk::api::project::sidecar::{sidecar_path, KProject};
use std::path::Path;

/// How ids of the kloxy project are found again in the EWF project.
pub(super) struct Ids<'a> {
    /// the symbol of the EWF project a symbol of the kloxy project is
    pub sym: &'a dyn Fn(PlacementId) -> Option<PlacementId>,
    /// the device of the EWF project a device of the kloxy project is
    pub device: &'a dyn Fn(DeviceId) -> Option<DeviceId>,
    /// the number of the sheet a symbol of the EWF project stands on
    pub page: &'a dyn Fn(PlacementId) -> Option<i64>,
}

fn lost(page: i64, text: String) -> Loss {
    Loss { sheet: Some(page), element: None, kind: LossKind::Attribute, text }
}

/// The plant model as the EWF project keeps it, and what that leaves out.
pub(super) fn for_ewf(plant: &PlantModel, ids: &Ids) -> (PlantModel, Vec<Loss>) {
    let mut out = plant.clone();
    let mut left = Vec::new();
    // the sheet and symbol a record stands at, its device link; `None` when it has no symbol in the EWF project
    let mut translate = |what: &str, aks: &str, page: i64, sym: PlacementId, ken: Option<DeviceId>| -> Option<(i64, PlacementId, Option<DeviceId>)> {
        let Some(target) = (ids.sym)(sym) else {
            left.push(lost(page, format!("{what} {aks}: das Symbol gibt es im EWF-Schema nicht, der Eintrag bleibt nur in KXS.")));
            return None;
        };
        let device = match ken {
            None => None,
            Some(k) => {
                let found = (ids.device)(k);
                if found.is_none() {
                    left.push(lost(page, format!("{what} {aks}: das verknüpfte Gerät gibt es im EWF-Schema nicht, die Verknüpfung bleibt nur in KXS.")));
                }
                found
            }
        };
        Some(((ids.page)(target).unwrap_or(page), target, device))
    };
    out.princ_labels = plant
        .princ_labels
        .iter()
        .filter_map(|l| {
            let (page, sym, ken) = translate("Textgruppe", &l.aks, l.page, l.sym, l.ken)?;
            Some(kxmodel::PrincipleLabel { page, sym, ken, ..l.clone() })
        })
        .collect();
    out.elec_refs = plant
        .elec_refs
        .iter()
        .filter_map(|l| {
            let (page, sym, ken) = translate("Verweis auf das Prinzipschema", &l.aks, l.page, l.sym, l.ken)?;
            Some(kxmodel::PrincipleLabel { page, sym, ken, ..l.clone() })
        })
        .collect();
    out.dp_marks = plant
        .dp_marks
        .iter()
        .filter_map(|m| {
            let (page, sym, _) = translate("Datenpunktmarken", &m.aks, m.page, m.sym, None)?;
            Some(kxmodel::DpMarks { page, sym, ..m.clone() })
        })
        .collect();
    (out, left)
}

/// Writes `plant` into the sidecar of the EWF project at `ewf`; `true` when the file changed. A project without a sidecar
/// gets one only when there is something to keep.
pub(super) fn save(ewf: &Path, s: &Session, plant: PlantModel) -> Result<bool, String> {
    let path = sidecar_path(ewf);
    let mut kp = match KProject::load(&path) {
        Some(kp) => kp,
        None if plant.is_empty() => return Ok(false),
        None => super::companions::default_project_file(s, s.page_nums().first().copied().unwrap_or(0)),
    };
    if kp.plant == plant {
        return Ok(false);
    }
    kp.plant = plant;
    kp.save(&path).map_err(|e| format!("Das Anlagenmodell liess sich nicht in {} schreiben: {e}", path.display()))?;
    Ok(true)
}

/// The plant model the sidecar of the EWF project at `ewf` keeps.
pub(super) fn load(ewf: &Path) -> PlantModel {
    KProject::load(&sidecar_path(ewf)).map(|k| k.plant).unwrap_or_default()
}
