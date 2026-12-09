//! What the properties header shows for the selection.

use crate::workspace::Workspace;
use serde::Serialize;

/// What the properties header shows for the selection.
#[derive(Serialize, Default)]
pub struct Inspect {
    pub count: usize,
    pub page: i64,
    pub device: Option<DeviceInfo>,
    /// sections of the inspector (filled only by `inspector::inspect_full`)
    pub detail: Option<crate::plant::inspector::InspectDetail>,
}

#[derive(Serialize)]
pub struct DeviceInfo {
    pub tag: String,
    pub handle: kxmodel::ElementId,
    pub parts: usize,
}

/// First selected device (group with a tag field): page, device, number of parts, tag text, tag.
pub(super) fn selected_device(w: &Workspace) -> Option<(i64, kxmodel::ElementId, usize, kxmodel::ElementId, String)> {
    let page = w.view.sel_page();
    let m = w.doc.session.as_ref()?.model(page)?;
    for i in w.sel_ids() {
        if let Some(d) = m.device_of(i) {
            if let Some(t) = d.text(&kxmodel::Field::Tag) {
                return Some((page, d.id, d.members.len(), t.id, t.text.replace('\n', " ")));
            }
        }
    }
    None
}

pub fn inspect(w: &Workspace) -> Inspect {
    let device = selected_device(w).map(|(_, a, b, _, tag)| DeviceInfo { tag, handle: a, parts: b });
    Inspect { count: w.view.selection().len(), page: w.view.sel_page(), device, detail: None }
}
