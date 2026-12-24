//! Read-only page evidence for a host-selected private revision.
use super::{HeatingJob, JobError};
use crate::check::readability::{print_findings, printed_extent};
use kxmodel::{draw::Prim, Sheet};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

type Regions = BTreeMap<String, [f64; 4]>;

fn region(prim: &Prim) -> Option<[f64; 4]> {
    match prim {
        Prim::Text { .. } => printed_extent(prim),
        Prim::Image { rect: [x, y, w, h], .. } | Prim::Placeholder { rect: [x, y, w, h], .. } => Some([*x, *y, x + w, y + h]),
        Prim::Path { pts, .. } => pts.iter().map(|&[x, y]| [x, y, x, y]).reduce(union),
    }
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

// A page-local register. Do not traverse another page through a net or a shared tag.
fn rows(sheet: &Sheet) -> BTreeMap<String, Value> {
    let mut rows = BTreeMap::new();
    // Net indices change when unrelated wires are inserted earlier in the book.
    let nets: Vec<_> = sheet.nets.iter().map(|net| net.pins.iter().chain(&net.wires).chain(&net.junctions).map(|id| id.as_u32()).min()).collect();
    let net_of = |id| sheet.net_of(id).and_then(|i| nets[i]);
    for d in sheet.devices.iter().chain(&sheet.locked_devices) {
        let id = d.id.as_u32();
        rows.insert(
            format!("device/{id}"),
            json!({"object":id,"tag":d.tag(),"article":d.article,"symbol":d.symbol_name,"at":d.at,
            "members":d.members.iter().map(|i|i.as_u32()).collect::<Vec<_>>()}),
        );
        for pin in &d.pins {
            let key = pin.id.as_u32();
            rows.insert(format!("pin/{key}"), json!({"object":key,"device":id,"name":pin.name,"at":pin.at,"net":net_of(pin.id)}));
        }
    }
    for wire in &sheet.wires {
        let id = wire.id.as_u32();
        rows.insert(format!("wire/{id}"), json!({"object":id,"from":wire.a,"to":wire.b,"net":net_of(wire.id)}));
    }
    for text in &sheet.texts {
        let id = text.id.as_u32();
        rows.insert(format!("text/{id}"), json!({"object":id,"at":text.at,"text":text.text,"size":text.size,"font":text.font}));
    }
    for dot in &sheet.junctions {
        let id = dot.id.as_u32();
        rows.insert(format!("junction/{id}"), json!({"object":id,"at":dot.at,"net":net_of(dot.id)}));
    }
    rows
}

impl HeatingJob {
    /// The image, list rows and print observations all come from the same loaded page.
    pub fn review_page(&mut self, base: &str, page: i64) -> Result<Value, JobError> {
        if !self.snapshot_pages(base)?.contains(&page) {
            return Err(JobError::InvalidInput {});
        }
        let doc = &mut self.workspace.doc;
        let items = doc.page_items(page);
        let sheet = doc.model(page).ok_or(JobError::InvalidInput {})?;
        let paper = sheet.header.paper;
        let mut regions = Regions::new();
        for item in items.iter() {
            let key = item.obj.map_or_else(|| "form".to_string(), |o| o.as_u32().to_string());
            if let Some(r) = region(&item.prim) {
                regions.entry(key).and_modify(|a| *a = union(*a, r)).or_insert(r);
            }
        }
        let warnings = print_findings(&doc.devices(), &sheet, &items, 1., 4., None);
        let findings = warnings
            .iter()
            .map(|(warning, owner)| {
                let object = owner.map_or_else(|| "form".to_string(), |id| id.as_u32().to_string());
                let id = format!("{:x}", Sha256::digest(format!("{base}/{page}/{warning}")));
                json!({"id":id,"object":object,"region":regions.get(&object),"message":warning})
            })
            .collect::<Vec<_>>();
        let svg = kxprint::svg::items_svg(paper[2], paper[3], items.iter().cloned());
        let pdf = kxprint::pdf::to_pdf(&[kxprint::pdf::PdfPage { width: paper[2], height: paper[3], items: items.as_ref().clone() }]);
        let print_digest = format!("{:x}", Sha256::digest(&pdf));
        let digest = format!("{:x}", Sha256::digest(svg.as_bytes()));
        let result = json!({"version":1,"revision":base,"page":page,"sheet":sheet.id.as_u32(),"paper":paper,
            "asset":{"sha256":digest,"mime":"image/svg+xml","bytes":svg.len(),"svg":svg},
            "regions":regions,"rows":rows(&sheet),"print":{"pdfSha256":print_digest,"bytes":pdf.len(),"scale":1,"minimumPt":4,"findings":findings}});
        self.current_source()?;
        Ok(result)
    }
}

#[test]
fn renaming_one_native_pin_only_changes_its_register_row() {
    let _settings = crate::settings::SettingsHere::enter();
    let copy = kxtest::Projekt::mehrzweckhalle("review-register");
    let w = crate::Workspace::open(copy.path());
    let mut sheet = (*w.doc.model(102).unwrap()).clone();
    let mut expected = rows(&sheet);
    let mut pins = sheet.devices.iter_mut().flat_map(|d| &mut d.pins);
    let changed = pins.next().unwrap();
    let key = format!("pin/{}", changed.id.as_u32());
    let neighbour = format!("pin/{}", pins.next().unwrap().id.as_u32());
    assert_ne!(key, neighbour);
    assert!(expected.contains_key(&neighbour));
    changed.name.push_str("-renamed");
    expected.get_mut(&key).unwrap()["name"] = json!(changed.name);
    assert_eq!(rows(&sheet), expected);
}
