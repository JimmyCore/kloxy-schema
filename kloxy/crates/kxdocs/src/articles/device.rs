//! An article on a device: setting its type, what a product would change, symbol and group for placing.

use super::*;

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

/// Sets the article type of a device (`obj`: an object of its group). If the catalog knows the type with a connection
/// pattern, the pins get the terminal names of the article. Returns the message.
pub fn apply_type(s: &mut Session, page: i64, sym: PlacementId, obj: ElementId, typ: &str, src: &ArtPaths) -> String {
    let typ = typ.trim();
    let product = if typ.is_empty() { None } else { article::find_product(&catalog_of(src), typ).cloned().filter(|p| p.connection.is_some()) };
    match product {
        Some(p) => article::apply(s, page, sym, &p).text(typ),
        None => {
            s.set_device_type(page, obj, typ);
            if typ.is_empty() {
                "Artikeltyp entfernt.".to_string()
            } else {
                format!("Artikeltyp {typ} gesetzt.")
            }
        }
    }
}

/// Before and after, if the device `sym` (type `typ_now`) got `product`.
pub fn plan_for(s: &Session, page: i64, sym: PlacementId, typ_now: &str, product: &str, src: &ArtPaths) -> Result<ArtPlan, String> {
    let new = find_product(src, product).ok_or_else(|| format!("Produkt „{product}“ gibt es im Katalog nicht."))?;
    let cat = catalog_of(src);
    let old = article::find_product(&cat, typ_now).cloned();
    let pins = article::pin_texts(s, page, sym);
    let sign = article::sign_of(s, sym);
    let p = article::plan(old.as_ref(), typ_now, &new, &pins, &sign, 0);
    Ok(ArtPlan { rows: p.rows.iter().map(|r| (r.what.to_string(), r.from.clone(), r.to.clone())).collect(), pins: p.pins, warnings: p.warnings })
}

/// The symbol and article group an article names for placing it: the symbol of the catalog product (may be empty) and
/// its group, else the group in the article data.
pub fn symbol_and_group(typ: &str, src: &ArtPaths) -> Result<(String, String), String> {
    let typ = typ.trim();
    let cat = catalog_of(src);
    let product = cat.products.iter().find(|p| p.typ.trim() == typ).or_else(|| cat.products.iter().find(|p| p.typ.trim().eq_ignore_ascii_case(typ)));
    let symbol = product.and_then(|p| p.connection.as_ref()).map(|c| c.symbol.trim().to_string()).unwrap_or_default();
    let group = product
        .map(|p| p.group.trim().to_string())
        .filter(|g| !g.is_empty())
        .or_else(|| articles_data(src).iter().find(|a| a.typ.trim() == typ).map(|a| a.group.trim().to_string()))
        .unwrap_or_default();
    if product.is_none() && group.is_empty() {
        return Err(format!("Artikel „{typ}“ gibt es weder im Artikelstamm noch in den Artikeldaten."));
    }
    Ok((symbol, group))
}
