//! Review catalogue changes against a saved drawing before publishing a new copy.
use super::ProjectDraft;
use kxcatalog::{equipment::evidence::Variant, repository::Articles, Catalog, Product, Status};
use kxproject::{ArticleMapping, Edit, Object, Project};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

fn proposed(old: &ArticleMapping, product: &Product) -> Result<ArticleMapping, String> {
    if product.meta.status != Status::Released {
        return Err("Artikel nicht freigegeben.".into());
    }
    if product.meta.version < old.version {
        return Err("Ältere Version. Vorherige Projektkopie verwenden.".into());
    }
    let mut selected: Option<&Variant> = None;
    for record in &product.evidence {
        let v = &record.observation().variant;
        if v.maker == old.variant.maker && v.series == old.variant.series && v.market == old.variant.market && v.order == old.variant.order {
            if selected.is_some_and(|prior| prior != v) {
                return Err("Mehrere Datenblattrevisionen. Variante zuerst klären.".into());
            }
            selected = Some(v);
        }
    }
    let variant = selected.ok_or("Variantenbeleg fehlt.")?;
    let mut next = old.clone();
    next.version = product.meta.version;
    next.variant = variant.clone();
    next.sources = super::articles::sources(product, &next);
    if next.version == old.version && next != *old {
        return Err("Quelle ohne Versionswechsel geändert.".into());
    }
    Ok(next)
}

fn read(root: &Path) -> Result<Catalog, String> {
    if !root.is_dir() {
        return Err("Katalogordner fehlt.".into());
    }
    let catalog = Catalog::open(root);
    if !catalog.problems.is_empty() || catalog.offline_since().is_some() {
        return Err("Katalog unvollständig oder nicht verfügbar.".into());
    }
    Ok(catalog)
}

impl ProjectDraft {
    fn article_changes(&self, base: &str, catalog: &dyn Articles) -> Result<(Value, Project), String> {
        if base != self.revision() || self.original != self.draft {
            return Err("Projektstand geändert.".into());
        }
        self.check()?;
        let index = super::articles::ArticleIndex::new(catalog);
        let mut included = std::collections::HashSet::new();
        let mut candidate = self.draft.clone();
        let mut rows = Vec::new();
        let mut blocked = false;
        let mut changed = 0;
        let mut digest = Sha256::new();
        digest.update(base.as_bytes());
        for (id, drawing) in self.draft.objects().schematics.iter().filter(|(_, d)| !d.article_mappings.is_empty()) {
            let store = self.mapping_source(drawing)?;
            let mut updated = drawing.clone();
            for mapping in &mut updated.article_mappings {
                if rows.len() >= 4096 {
                    return Err("Zu viele Zuordnungen für eine Prüfung.".into());
                }
                let mut row = json!({"drawing":id.as_u32(),"placement":mapping.placement.as_i64(),"symbol":mapping.symbol,
                    "article":mapping.article,"from":mapping.version,"variant":mapping.variant});
                let result = match index.unique(&mapping.article) {
                    Err(e) => Err(e),
                    Ok(product) => {
                        row["to"] = json!(product.meta.version);
                        row["successor"] = json!(product.meta.successor);
                        row["status"] = json!(product.meta.status);
                        if included.insert(&product.meta.id) {
                            digest.update(serde_json::to_vec(product).map_err(|e| e.to_string())?);
                        }
                        proposed(mapping, product).and_then(|next| {
                            super::articles::check_mapping(&store, &next, product)?;
                            Ok(next)
                        })
                    }
                };
                match result {
                    Err(reason) => {
                        blocked = true;
                        row["reason"] = reason.into();
                    }
                    Ok(next) if next != *mapping => {
                        changed += 1;
                        row["previousSources"] = json!(mapping.sources);
                        row["sources"] = json!(next.sources);
                        row["nextVariant"] = json!(next.variant);
                        *mapping = next;
                    }
                    Ok(_) => {}
                }
                rows.push(row);
            }
            if &updated != drawing {
                candidate.apply(&Edit::Set(id.into(), Object::Schematic(updated))).map_err(|e| e.to_string())?;
            }
        }
        self.check()?;
        digest.update(candidate.to_text().as_bytes());
        digest.update(serde_json::to_vec(&rows).map_err(|e| e.to_string())?);
        let token = (!blocked && changed > 0).then(|| format!("{:x}", digest.finalize()));
        let status = if blocked { "blocked" } else { "completed" };
        Ok((
            json!({"version":1,"operation":"native.products","revision":base,"status":status,"verdict":"incomplete",
            "changed":changed,"rows":rows,"previewId":token,"omitted":["unmappedProducts","engineeringRelease"]}),
            candidate,
        ))
    }

    /// No migration token is issued when a single mapped interface is unresolved.
    pub fn preview_products(&self, base: &str, root: &Path) -> Result<Value, String> {
        self.article_changes(base, &read(root)?).map(|(report, _)| report)
    }

    /// Keep the original as the rollback point. Recheck catalogue and drawings inside staging.
    pub fn migrate_products(mut self, base: &str, root: &Path, expected: &str, target: &Path) -> Result<Value, String> {
        let catalog = read(root)?;
        let (mut report, candidate) = self.article_changes(base, &catalog)?;
        if report["previewId"].as_str() != Some(expected) {
            return Err("Vorschau fehlt oder wurde geändert.".into());
        }
        self.draft = candidate;
        let file = self.file.file_name().ok_or("Projektdatei fehlt.")?;
        let project = self.publish_checked(target, |stage| {
            let current = read(root)?;
            let source = Self::open(&self.file)?;
            let (again, _) = source.article_changes(base, &current)?;
            if again != report {
                return Err("Katalog seit der Freigabe geändert.".into());
            }
            Self::open(&stage.join(file))?.check_articles(&current)
        })?;
        report["project"] = json!(project);
        Ok(report)
    }
}
