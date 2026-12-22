//! An article on a device: setting its type, what a product would change, symbol and group for placing.

use super::*;
use kxcatalog::repository::Articles;
use kxmodel::edit::{Edit, EditError, Schematic};

/// What assigning a product to the device would change.
#[derive(Serialize, Clone, Debug)]
pub struct ArtPlan {
    pub rows: Vec<(String, String, String)>,
    /// pin from 1, now, after
    pub pins: Vec<(usize, String, String)>,
    pub warnings: Vec<String>,
}

/// A catalog product by id, else by type.
pub fn find_product(src: &ArtPaths, id_or_typ: &str) -> Option<Product> {
    let cat = catalog_of(src);
    cat.product(id_or_typ.trim()).cloned().or_else(|| article::find_product(&cat, id_or_typ).cloned())
}

/// Sets the article type of a device (`obj`: an object of its group), on either store. If the catalog knows the type with
/// a connection pattern, the pins get the terminal names of the article. Returns the message.
pub fn apply_type<S: Schematic + ?Sized>(s: &mut S, page: i64, obj: ElementId, typ: &str, src: &ArtPaths) -> Result<String, EditError> {
    let typ = typ.trim();
    let product = if typ.is_empty() { None } else { article::resolve_type(&catalog_of(src), typ).map_err(EditError::Refused)?.cloned() };
    if let Some(p) = &product {
        require_legacy_mapping(p).map_err(EditError::Refused)?;
    }
    if let Some(p) = product.filter(|p| p.connection.is_some()) {
        let done = article::apply(s, page, obj, &p);
        return if done.found { Ok(done.text(typ)) } else { Err(EditError::NoElement(obj)) };
    }
    kxsdk::api::ops::apply(s, page, |sheet| Edit::SetArticle { sheet, device: obj, article: typ.to_string() })?;
    Ok(if typ.is_empty() { "Artikeltyp entfernt.".to_string() } else { format!("Artikeltyp {typ} gesetzt.") })
}

/// Variant records require a named mapping. Never convert their leads to
/// legacy, position-based terminal names on the way into a drawing.
pub fn require_legacy_mapping(product: &Product) -> Result<(), String> {
    if !product.evidence.is_empty() {
        return Err("Produktvariante benötigt eine geprüfte Anschlusszuordnung.".into());
    }
    if product.meta.status == Status::Deprecated {
        return Err("Artikel zurückgezogen.".into());
    }
    Ok(())
}

/// Before and after, if the device `d` got `product`.
pub fn plan_for(d: &kxmodel::Placement, product: &str, src: &ArtPaths) -> Result<ArtPlan, String> {
    let new = find_product(src, product).ok_or_else(|| format!("Produkt „{product}“ gibt es im Katalog nicht."))?;
    let cat = catalog_of(src);
    require_legacy_mapping(&new)?;
    let old = article::find_product(&cat, &d.article).cloned();
    let p = article::plan(old.as_ref(), &d.article, &new, &article::pin_texts(d), &d.symbol_name, 0);
    Ok(ArtPlan { rows: p.rows.iter().map(|r| (r.what.to_string(), r.from.clone(), r.to.clone())).collect(), pins: p.pins, warnings: p.warnings })
}

/// The symbol and article group an article names for placing it: the symbol of the catalog product (may be empty) and
/// its group. Legacy data can only supply a type absent from the catalogue.
pub fn symbol_and_group(typ: &str, src: &ArtPaths) -> Result<(String, String), String> {
    let typ = typ.trim();
    let cat = catalog_of(src);
    let product = article::resolve_type(&cat, typ)?;
    if let Some(p) = product {
        require_legacy_mapping(p)?;
    }
    let symbol = product.and_then(|p| p.connection.as_ref()).map(|c| c.symbol.trim().to_string()).unwrap_or_default();
    let group = match product {
        Some(p) => p.group.trim().to_owned(),
        None => {
            let data = articles_data(src);
            let mut hits = data.iter().filter(|a| a.typ.trim().eq_ignore_ascii_case(typ));
            let group = hits.next().map(|a| a.group.trim().to_string()).unwrap_or_default();
            if hits.next().is_some() {
                return Err(format!("Mehrere Einträge für {typ} in den Artikeldaten."));
            }
            group
        }
    };
    if product.is_none() && group.is_empty() {
        return Err(format!("Artikel „{typ}“ gibt es weder im Artikelstamm noch in den Artikeldaten."));
    }
    Ok((symbol, group))
}
