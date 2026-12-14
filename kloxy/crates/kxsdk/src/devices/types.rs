//! The device type of a device and the connections it has by its type and options, beside what is drawn. PLC module
//! data is the first source ([`kxplc::device_type`]).

use super::connections::connections;
use kxcatalog::{ConnKind, ConnRole, DeviceType, Origin};
use kxmodel::{DeviceId, Devices, PlacementId};
use kxplc::ModuleType;

/// The article of a device: of its main symbol, else of any other view.
pub fn article_of(devs: &Devices, dev: DeviceId) -> Option<&str> {
    let mut views: Vec<_> = devs.placements_of(dev).collect();
    views.sort_by_key(|p| (p.role != kxmodel::Role::Main, p.id));
    views.into_iter().map(|p| p.article.trim()).find(|a| !a.is_empty())
}

/// The device type of a device by its article: from `types` (the company catalog), else from the PLC module data
/// (`module` gives the module type of an article).
pub fn type_of(devs: &Devices, dev: DeviceId, types: &[DeviceType], module: impl FnOnce(&str) -> Option<ModuleType>) -> Option<DeviceType> {
    let article = article_of(devs, dev)?;
    kxcatalog::device_type::find(types, "", article).cloned().or_else(|| module(article).as_ref().map(from_module))
}

/// A connection of a device: from its type (with the chosen options) or only drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct TypedConn {
    pub name: String,
    pub label: String,
    pub role: ConnRole,
    pub kind: ConnKind,
    /// group it belongs to (channel, port), empty when none
    pub group: String,
    /// the option that brings it, by key and label; `None` when the type always has it
    pub option: Option<(String, String)>,
    /// the type does not know it: drawn only (or the device has no type)
    pub drawn_only: bool,
    pub origin: Origin,
    /// the views that show it
    pub views: Vec<PlacementId>,
}

/// The connections of a device: those of its type `ty` with the options `chosen`, in the type's order, then those
/// drawn that the type does not know. Without a type, what is drawn.
pub fn typed_connections(devs: &Devices, dev: DeviceId, ty: Option<&DeviceType>, chosen: &[String]) -> Vec<TypedConn> {
    let drawn = connections(devs, dev);
    let views_of = |name: &str| drawn.iter().find(|s| s.name == name).map(|s| s.views.clone()).unwrap_or_default();
    let mut out: Vec<TypedConn> = ty
        .map(|t| t.connections_with(chosen))
        .unwrap_or_default()
        .into_iter()
        .map(|(c, o)| TypedConn {
            name: c.name.clone(),
            label: c.label.clone(),
            role: c.role,
            kind: c.kind,
            group: c.group.clone(),
            option: o.map(|o| (o.key.clone(), o.label.clone())),
            drawn_only: false,
            origin: c.origin,
            views: views_of(&c.name),
        })
        .collect();
    for s in drawn {
        if !out.iter().any(|c| c.name == s.name) {
            out.push(TypedConn {
                name: s.name,
                label: String::new(),
                role: ConnRole::Other,
                kind: ConnKind::Terminal,
                group: String::new(),
                option: None,
                drawn_only: true,
                origin: Origin::Stored,
                views: s.views,
            });
        }
    }
    out
}

pub use kxplc::device_type::{from_module, module_type_id, role_of, BUS_5V, BUS_VPLUS};
