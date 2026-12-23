//! Resolve a local requirements manifest against an already imported catalogue.
use kxcatalog::{
    equipment::evidence::{Fact, Variant},
    Catalog, Status,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    revision: String,
    roles: Vec<Role>,
    #[serde(default)]
    overrides: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Role {
    role: String,
    target: Option<Target>,
    article: String,
    version: u32,
    variant: Variant,
    symbol: String,
    typical: Option<String>,
    facts: Vec<Fact>,
}

pub(super) struct Coverage {
    pub pin: String,
    raw: Vec<u8>,
    pub report: Value,
    pub blocked: bool,
    roles: Vec<Role>,
}

impl Coverage {
    pub fn covers(&self, mapping: &kxproject::ArticleMapping) -> bool {
        self.roles
            .iter()
            .any(|r| r.article == mapping.article && r.version == mapping.version && r.variant == mapping.variant && r.symbol == mapping.symbol && mapping.facts.iter().all(|f| r.facts.contains(f)))
    }
}

pub(super) fn load(root: &Path, catalog: &Catalog) -> Result<Option<Coverage>, String> {
    let path = root.canonicalize().map_err(|e| e.to_string())?.join("SCHEMA-DATA.json");
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
        Ok(_) => {}
    }
    let mut data = Vec::new();
    kxscript::host::open_input(&path).and_then(|file| file.take(1048577).read_to_end(&mut data)).map_err(|e| e.to_string())?;
    if data.len() > 1048576 {
        return Err("Produktpaket zu gross.".into());
    }
    let spec: Manifest = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if spec.format != 1 || spec.revision.trim().is_empty() || spec.revision.len() > 128 || spec.roles.is_empty() || spec.roles.len() > 4096 {
        return Err("Ungültiges Produktpaket.".into());
    }
    let mut digest = Sha256::new();
    digest.update(&data);
    let index = super::articles::ArticleIndex::new(catalog);
    let mut targets = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut gaps = Vec::new();
    let mut counts = BTreeMap::<&str, [usize; 2]>::new();
    for role in &spec.roles {
        if role.role.trim().is_empty() || !seen.insert(role.role.as_str()) {
            return Err("Rolle fehlt oder ist doppelt.".into());
        }
        if let Some(t) = &role.target {
            if t.drawing == 0 || t.equipment.trim().is_empty() || t.principle.trim().is_empty() || !targets.insert((t.drawing, &t.equipment)) {
                return Err("Ungültiges oder doppeltes Zeichnungsziel.".into());
            }
        }
        let counts = counts.entry(&role.variant.maker).or_default();
        counts[0] += 1;
        let mut check = || -> Result<(), String> {
            if spec.overrides.get(&role.role).is_some_and(|a| a != &role.article) {
                return Err("Firmenvorgabe widerspricht dem Paket.".into());
            }
            let product = index.unique(&role.article)?;
            if product.meta.version != role.version || product.meta.status != Status::Released {
                return Err("Artikelversion nicht freigegeben.".into());
            }
            if role.symbol.trim().is_empty() || product.connection.as_ref().is_none_or(|c| c.symbol != role.symbol) {
                return Err("Symbolzuordnung fehlt.".into());
            }
            let facts = product.verified_facts(&role.variant)?;
            if role.facts.is_empty() || !role.facts.iter().all(|f| facts.contains(&f)) {
                return Err("Schnittstellenbeleg fehlt.".into());
            }
            if let Some(id) = &role.typical {
                let t = catalog.typical(id).filter(|t| t.meta.status == Status::Released).ok_or("Typikal fehlt.")?;
                digest.update(serde_json::to_vec(t).map_err(|e| e.to_string())?);
            }
            digest.update(serde_json::to_vec(product).map_err(|e| e.to_string())?);
            Ok(())
        };
        match check() {
            Ok(()) => counts[1] += 1,
            Err(reason) => gaps.push(json!({"role":role.role,"article":role.article,"reason":reason})),
        }
    }
    if spec.overrides.keys().any(|k| !seen.contains(k.as_str())) {
        return Err("Unbekannte Firmenvorgabe.".into());
    }
    let pin = format!("{}@{:x}", spec.revision, digest.finalize());
    let manufacturers = counts.into_iter().map(|(maker, [required, verified])| json!({"maker":maker,"required":required,"verified":verified})).collect::<Vec<_>>();
    let report = json!({"revision":spec.revision,"pin":pin,"uncovered":gaps,"manufacturers":manufacturers});
    Ok(Some(Coverage { raw: data, pin, report, blocked: !gaps.is_empty(), roles: spec.roles }))
}

/// Materialise just the declared records in a new directory. Reopen before publication.
pub fn product_pack(root: &Path, copy: Option<(&Path, &str)>) -> Result<Value, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let catalog = Catalog::open(&root);
    let package = load(&root, &catalog)?.ok_or("Paketbeschreibung fehlt.")?;
    let mut result = json!({"status":if package.blocked{"blocked"}else{"completed"},"pack":package.report,"published":false});
    let Some((target, expected)) = copy else { return Ok(result) };
    if package.blocked || package.pin != expected || !catalog.problems.is_empty() {
        return Err("Produktpaket unvollständig oder geändert.".into());
    }
    let parent = target.parent().ok_or("Ziel fehlt.")?.canonicalize().map_err(|e| e.to_string())?;
    if parent.starts_with(&root) {
        return Err("Ziel innerhalb der Quelle.".into());
    }
    let products = package.roles.iter().map(|r| r.article.as_str()).collect::<BTreeSet<_>>();
    let typicals = package.roles.iter().filter_map(|r| r.typical.as_deref()).collect::<BTreeSet<_>>();
    let validate = |dir: &Path| -> Result<(), String> {
        let copy = Catalog::open(dir);
        if !copy.problems.is_empty() || copy.products.len() != products.len() || copy.typicals.len() != typicals.len() || load(dir, &copy)?.is_none_or(|p| p.blocked || p.pin != expected) {
            return Err("Ziel enthält eine andere Version oder zusätzliche Einträge.".into());
        }
        Ok(())
    };
    if target.try_exists().map_err(|e| e.to_string())? {
        validate(target)?;
        result["unchanged"] = true.into();
        return Ok(result);
    }
    kxadapter::native::publish_import(target, |stage| {
        catalog.export_selection(stage, &products, &typicals)?;
        std::fs::write(stage.join("SCHEMA-DATA.json"), &package.raw).map_err(|e| e.to_string())?;
        validate(stage)
    })?;
    result["published"] = true.into();
    Ok(result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    drawing: u32,
    equipment: String,
    principle: String,
}

impl Coverage {
    pub fn missing_drawings(&self, project: &kxproject::Project) -> Vec<u32> {
        let ids = project.objects().schematics.iter().map(|(id, _)| id.as_u32()).collect::<BTreeSet<_>>();
        self.roles.iter().filter_map(|r| r.target.as_ref().map(|t| t.drawing)).filter(|id| !ids.contains(id)).collect::<BTreeSet<_>>().into_iter().collect()
    }
    pub fn targets(&self, id: u32) -> bool {
        self.roles.iter().any(|r| r.target.as_ref().is_some_and(|t| t.drawing == id))
    }

    /// Resolve explicit equipment references in both drawings before proposing a first binding.
    pub fn bind(&self, id: u32, store: &mut kxkxp::store::Project, drawing: &mut kxproject::Schematic, index: &super::articles::ArticleIndex<'_>) -> Result<usize, String> {
        use kxmodel::edit::{Book, Store};
        let targets = self.roles.iter().filter_map(|r| Some((r, r.target.as_ref()?))).filter(|(_, t)| t.drawing == id);
        let pages = store.sheets();
        let mut devices = BTreeMap::new();
        let mut views = BTreeMap::new();
        for page in pages {
            let sheet = store.open_sheet(page.number).and_then(|i| store.sheet(i)).ok_or("Vorlagenblatt fehlt.")?;
            for d in &sheet.devices {
                let Some(placement) = d.placement else { continue };
                if store.is_principle(page.number) {
                    if let Some(master) = d.master {
                        views.entry(master).and_modify(|slot| *slot = None).or_insert(Some((sheet.id, placement, d.symbol_name.clone())));
                    }
                } else {
                    for text in d.texts.iter().filter(|t| t.field == kxmodel::Field::Text(3)) {
                        devices.entry(text.text.clone()).and_modify(|slot| *slot = None).or_insert(Some((sheet.id, placement, d.symbol_name.clone())));
                    }
                }
            }
        }
        let mut added = 0;
        for (r, t) in targets {
            let (sheet, placement, symbol) = devices.get(&t.equipment).and_then(Clone::clone).ok_or("Gerät fehlt oder ist mehrdeutig.")?;
            let (process, linked, graphic) = views.get(&placement).and_then(Clone::clone).ok_or("Prinzipverweis fehlt oder ist mehrdeutig.")?;
            if symbol != r.symbol || graphic != t.principle {
                return Err(format!("Grafikkonflikt bei {}", r.role));
            }
            let principle = kxproject::PrincipleView { sheet: process, placement: linked, symbol: graphic };
            if let Some(old) = drawing.article_mappings.iter().find(|m| m.placement == placement) {
                if old.article != r.article || old.principle.as_ref() != Some(&principle) {
                    return Err(format!("Lokale Zuordnung bei {} zuerst prüfen.", r.role));
                }
                continue;
            }
            let product = index.unique(&r.article)?;
            let mut mapping = kxproject::ArticleMapping {
                sheet,
                placement,
                symbol,
                principle: Some(principle),
                article: r.article.clone(),
                version: r.version,
                variant: r.variant.clone(),
                facts: r.facts.clone(),
                sources: vec![],
            };
            mapping.sources = super::articles::sources(product, &mapping);
            super::articles::check_mapping(store, &mapping, product)?;
            drawing.article_mappings.push(mapping);
            added += 1;
        }
        Ok(added)
    }
}
