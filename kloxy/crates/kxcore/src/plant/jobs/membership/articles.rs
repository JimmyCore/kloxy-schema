//! A mapping belongs to the KXP drawing membership, never to a list quantity.
use super::{local_path, ProjectDraft};
use kxcatalog::{repository::Articles, Product};
use kxmodel::edit::Store;
use kxproject::{ArticleMapping, Edit, Id, Object, Schematic};
use kxsdk::api::plant::article::interface::electrical_pins;

pub(super) struct ArticleIndex<'a>(std::collections::HashMap<&'a str, Option<&'a Product>>);
impl<'a> ArticleIndex<'a> {
    pub(super) fn new(catalog: &'a dyn Articles) -> Self {
        let mut entries = std::collections::HashMap::new();
        for product in catalog.products() {
            entries.entry(product.meta.id.as_str()).and_modify(|slot| *slot = None).or_insert(Some(product));
        }
        Self(entries)
    }

    pub(super) fn unique(&self, id: &str) -> Result<&'a Product, String> {
        self.0.get(id).ok_or("Artikel fehlt.")?.ok_or_else(|| "Mehrdeutiger Artikel.".into())
    }
}

pub(super) fn check_mapping(drawing: &dyn Store, mapping: &ArticleMapping, product: &Product) -> Result<(), String> {
    if product.meta.id != mapping.article {
        return Err("Artikelzuordnung geändert.".into());
    }
    if sources(product, mapping) != mapping.sources {
        return Err("Produktbelege geändert.".into());
    }
    let sheet = drawing.sheet(mapping.sheet).ok_or("Blatt fehlt.")?;
    if sheet.kind.is_estimated() || sheet.kind.value != kxmodel::SheetKind::Electrical {
        return Err("Elektroblatt erforderlich.".into());
    }
    let place = sheet.placement(mapping.placement).ok_or("Platzierung fehlt.")?;
    if place.symbol_name != mapping.symbol || (!place.article.trim().is_empty() && place.article.trim() != product.typ.trim()) {
        return Err("Symbol oder Artikeltyp geändert.".into());
    }
    if let Some(view) = &mapping.principle {
        let model = drawing.sheet(view.sheet).ok_or("Prinzipblatt fehlt.")?;
        if model.kind.is_estimated() || model.kind.value != kxmodel::SheetKind::Principle {
            return Err("Prinzipblatt erforderlich.".into());
        }
        let linked = model.placement(view.placement).ok_or("Prinzipsymbol fehlt.")?;
        if linked.role != kxmodel::Role::Linked || linked.master != Some(mapping.placement) || linked.symbol_name != view.symbol || view.symbol.trim().is_empty() {
            return Err("Prinzipsymbol oder Zuordnung zum Hauptgerät geändert.".into());
        }
    }
    electrical_pins(product, mapping.version, &mapping.variant, &mapping.facts, &place.symbol_name, &place.pins)?;
    Ok(())
}

pub(super) fn sources(product: &Product, mapping: &ArticleMapping) -> Vec<kxcatalog::equipment::evidence::Record> {
    product.evidence.iter().filter(|r| r.observation().variant == mapping.variant).cloned().collect()
}

impl ProjectDraft {
    pub(super) fn mapping_source(&self, drawing: &Schematic) -> Result<kxkxp::store::Project, String> {
        let input = self.inputs.get(&local_path(&drawing.file())?).ok_or("Zeichnung fehlt.")?;
        input.check()?;
        kxadapter::native::open_kxs(&input.source, None)
    }

    /// Copy reviewed sources from the catalogue. Never trust supplied reviewers.
    pub fn pin_article(&mut self, id: Id<Schematic>, mut mapping: ArticleMapping, catalog: &dyn Articles) -> Result<(), String> {
        let mut drawing = self.draft.objects().schematics.get(id).ok_or("Zeichnung fehlt.")?.clone();
        let product = ArticleIndex::new(catalog).unique(&mapping.article)?;
        mapping.sources = sources(product, &mapping);
        check_mapping(&self.mapping_source(&drawing)?, &mapping, product)?;
        if let Some(old) = drawing.article_mappings.iter().find(|m| m.placement == mapping.placement) {
            if old == &mapping {
                return Ok(());
            }
            return Err("Bestehende Zuordnung zuerst prüfen.".into());
        }
        if drawing.product_pack.is_some() {
            return Err("Gebundenes Produktpaket zuerst aktualisieren.".into());
        }
        drawing.article_mappings.push(mapping);
        self.draft.apply(&Edit::Set(id.into(), Object::Schematic(drawing))).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Re-resolve each placement against its native sheet after moving or reopening a project.
    pub fn check_articles(&self, catalog: &dyn Articles) -> Result<(), String> {
        self.check()?;
        let index = ArticleIndex::new(catalog);
        for (_, drawing) in self.draft.objects().schematics.iter().filter(|(_, d)| !d.article_mappings.is_empty()) {
            let store = self.mapping_source(drawing)?;
            for mapping in &drawing.article_mappings {
                index.unique(&mapping.article).and_then(|p| check_mapping(&store, mapping, p)).map_err(|e| format!("{} / {}: {e}", drawing.name, mapping.article))?;
            }
        }
        Ok(())
    }
}
