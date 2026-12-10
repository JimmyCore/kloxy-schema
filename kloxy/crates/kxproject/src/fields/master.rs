//! Fields of the master data a project refers to.

use super::{number, Access, Catalog, Defs, FieldType, Subject};

pub(super) fn define(c: &mut Catalog) {
    let m = Access::Master;
    Defs::of(c, Subject::Article)
        .text("number", "Artikel", m.clone())
        .text("name", "Bezeichnung", m.clone())
        .text("maker", "Hersteller", m.clone())
        .text("supplier", "Lieferant", m.clone())
        .text("order_number", "Artikelnr.", m.clone())
        .text("etim", "ETIM-Klasse", m.clone())
        .field("price", "Preis", FieldType::Money, m.clone())
        .field("width_mm", "Breite", number("mm"), m.clone())
        .field("mass_kg", "Masse", number("kg"), m.clone())
        .text("mounting", "Montageart", m);
}
