//! Explicit host exchange. Conversion never changes a linked original.
use kxadapter::{Basis, Capability, Registry, Report};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

fn snapshot(path: &Path) -> Result<String, String> {
    let mut digest = Sha256::new();
    if path.is_dir() && !kxadapter::native::is_kxs(path) {
        digest.update(kxkxp::io::canonical(&kxadapter::ewf::hash_files(path)?));
    } else if path.is_dir() {
        for (name, bytes) in kxkxp::io::folder_files(path).map_err(|e| e.to_string())? {
            digest.update(name.as_bytes());
            digest.update(Sha256::digest(bytes));
        }
    } else {
        std::io::copy(&mut kxscript::host::open_input(path).map_err(|e| e.to_string())?, &mut digest).map_err(|e| e.to_string())?;
    }
    Ok(format!("{:x}", digest.finalize()))
}

pub fn exchange(registry: &Registry, source: &Path, target: &Path, basis: &Basis, expected: Option<&str>) -> Result<Value, String> {
    let source = source.canonicalize().map_err(|e| e.to_string())?;
    let parent = target.parent().ok_or("Ziel fehlt.")?.canonicalize().map_err(|e| e.to_string())?;
    let target = parent.join(target.file_name().ok_or("Dateiname fehlt.")?);
    let export = kxadapter::native::is_kxs(&source);
    let adapter = registry.find(if export { &target } else { &source }).ok_or("Format fehlt.")?;
    if !export && !target.extension().is_some_and(|e| e.eq_ignore_ascii_case("kxs")) {
        return Err("Konvertierung benötigt KXS.".into());
    }
    let inputs = std::iter::once(source.as_path()).chain(basis.template.as_deref()).chain(basis.form.as_deref()).collect::<Vec<_>>();
    for path in &inputs {
        if parent.starts_with(path.canonicalize().map_err(|e| e.to_string())?) {
            return Err("Ziel innerhalb der Quelle.".into());
        }
    }
    let revisions = || inputs.iter().map(|p| snapshot(p)).collect::<Result<Vec<_>, _>>();
    let before = revisions()?;
    let mut losses = Vec::new();
    let mut folder = if export {
        let folder = kxkxp::Folder::open(&source).map_err(|e| e.to_string())?;
        let data = &folder.data;
        let caps = adapter.holds();
        if !caps.contains(&Capability::Devices) {
            for d in &data.devices {
                losses.push(json!({"device":d.id,"tag":d.tag}));
            }
        }
        if !caps.contains(&Capability::Symbols) {
            for s in &data.symbols {
                losses.push(json!({"symbol":s.name}));
            }
        }
        if !caps.contains(&Capability::Potentials) {
            for p in &data.potentials {
                losses.push(json!({"potential":p.id}));
            }
        }
        if !caps.contains(&Capability::Attributes) {
            for p in &data.placements {
                losses.push(json!({"placement":p.id,"sheet":p.sheet,"risk":"attributes"}));
            }
        }
        Some(folder)
    } else {
        None
    };
    let mut preview = None;
    let review = |caps: &[Capability], report: &Report| -> Result<(), String> {
        if revisions()? != before {
            return Err("Quelldaten geändert.".into());
        }
        let mut info = json!({"operation":if export{"export"}else{"convert"},"format":adapter.format().name,
            "capabilities":caps.iter().map(|c|format!("{c:?}")).collect::<Vec<_>>(),"risks":losses,
            "notes":report.notes,"sheets":report.sheets,"devices":report.devices,"elements":report.elements});
        let token = format!("{:x}", Sha256::digest(json!([source, target, before, info]).to_string()));
        if let Some(id) = expected {
            if id != token {
                return Err("Vorschau veraltet.".into());
            }
        }
        info["previewId"] = token.into();
        info["published"] = expected.is_some().into();
        preview = Some(info);
        expected.map(|_| ()).ok_or_else(|| "Nur Vorschau.".into())
    };
    let result = if let Some(folder) = &mut folder { registry.export_reviewed(folder, &target, basis, review) } else { registry.import_reviewed(&source, &target, review) };
    if expected.is_some() || preview.is_none() {
        result?;
    }
    preview.ok_or("Keine Vorschau.".into())
}
pub fn exchange_file(source: &Path, target: &Path, template: Option<&Path>, form: Option<&Path>, expected: Option<&str>) -> Result<Value, String> {
    let basis = Basis { template: template.map(Path::to_path_buf), form: form.map(Path::to_path_buf) };
    exchange(&Registry::standard(), source, target, &basis, expected)
}
