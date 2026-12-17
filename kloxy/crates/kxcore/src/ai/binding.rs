//! Binding a requested item to a device. Searching the catalogue is the job of `search_article_master`; here the chosen
//! candidate (a field device of the library, or an article of the catalogue with its symbol) is checked against what the
//! request names explicitly before anything is drawn ([`kxagents::fit`]), and after drawing the requested function goes
//! into the description of the device and the article into its type.

use crate::workspace::Workspace;
use kxagents::fit::{self, Candidate, Fact, Requirement, Variant};
use kxcatalog::{
    repository::{Articles, DeviceTypeRepository},
    Origin, Product, Status,
};
use kxmodel::edit::Edit;
use kxmodel::{Class, ElementId, FieldKind, Signal};

/// The article for an id of the catalogue, else for its type.
pub(crate) fn article(cat: &dyn Articles, key: &str) -> Result<Product, String> {
    let k = key.trim();
    if let Some(product) = cat.product(k) {
        return Ok(product.clone());
    }
    let mut matches = cat.products().iter().filter(|p| p.typ.eq_ignore_ascii_case(k));
    match (matches.next(), matches.next()) {
        (Some(product), None) => Ok(product.clone()),
        (None, _) => Err(format!("Artikel „{k}“ gibt es im Katalog nicht. Suche ihn mit search_article_master und nenne seine 'id'.")),
        _ => Err(format!("Typ „{k}“ ist mehrdeutig. Wähle mit search_article_master die eindeutige Artikel-ID.")),
    }
}

/// The role of a library symbol of kind `kind` (a field device), as the library states it.
fn role_of_kind(kind: &str) -> Option<FieldKind> {
    match kxmodel::kindcode::class_and_role(kind).0 {
        Class::Field(f) => Some(f),
        _ => None,
    }
}

/// What a library symbol says of itself: its role by its kind, signal and variant by its name.
pub(crate) fn symbol_candidate(name: &str, kind: &str) -> Candidate {
    let source = format!("Symbol „{name}“");
    Candidate {
        name: source.clone(),
        role: role_of_kind(kind).map(|r| Fact::confirmed(r, &source)),
        signal: Signal::parse_loose(name).map(|s| Fact::confirmed(s, &source)),
        variant: Signal::parse_loose(name).and_then(Variant::of_signal).or_else(|| Variant::in_words(name)).map(|v| Fact::confirmed(v, &source)),
    }
}

/// What an article says, drawn with the symbol `name` of kind `kind`: its signal from the connection picture, else from
/// its device type; confirmed only for a released article and a value entered or read from a data sheet. The role
/// comes from the symbol.
pub(crate) fn article_candidate(cat: &dyn DeviceTypeRepository, p: &Product, name: &str, kind: &str) -> Candidate {
    let released = p.meta.status == Status::Released;
    let source = format!("Artikel {}{}", p.typ, if released { String::new() } else { format!(" ({})", p.meta.status.label()) });
    let from_picture = p.connection.as_ref().and_then(|c| Signal::parse_loose(&c.signal)).map(|s| (s, released));
    let from_type = || {
        let t = cat.device_type_for(&p.maker, &p.typ)?;
        t.connections.iter().find_map(|c| c.limits.signals.iter().find_map(|s| Signal::parse_loose(s)).map(|s| (s, released && c.origin != Origin::Estimated)))
    };
    let signal = from_picture.or_else(from_type);
    let words = format!("{} {}", p.name, p.typ);
    Candidate {
        name: format!("{source} als „{name}“"),
        role: role_of_kind(kind).map(|r| Fact::confirmed(r, format!("Symbol „{name}“"))),
        signal: signal.map(|(s, ok)| fact(s, ok, &source)),
        variant: signal.and_then(|(s, ok)| Variant::of_signal(s).map(|v| fact(v, ok, &source))).or_else(|| Variant::in_words(&words).map(|v| fact(v, released, &source))),
    }
}

/// A value of `source`, confirmed or not.
fn fact<T>(value: T, confirmed: bool, source: &str) -> Fact<T> {
    if confirmed {
        Fact::confirmed(value, source)
    } else {
        Fact::unconfirmed(value, source)
    }
}

/// The candidate's shortfalls against `r` as one sentence; `None` when it satisfies every named property.
pub(crate) fn shortfall(r: &Requirement, c: &Candidate) -> Option<String> {
    fit::check(r, c).err().map(|u| fit::text(&u))
}

impl Workspace {
    /// Writes what the item was asked for into the device `id` on `page`: the function into its description (the symbol
    /// gets the field when it has none) and the article into its type.
    pub(crate) fn bind_device(&mut self, page: i64, id: ElementId, label: &str, article: Option<&Product>) -> Result<(), String> {
        let sheet = self.doc.sheet_id(page).ok_or("Blatt nicht gefunden")?;
        let m = self.doc.model(page).ok_or("Blatt nicht gefunden")?;
        let d = m.devices.iter().find(|d| d.id == id).ok_or("Das Gerät ist nicht mehr da.")?;
        let mut edits = if label.is_empty() { Vec::new() } else { crate::docs::listcells::desc_edits(sheet, d, label)? };
        if let Some(p) = article {
            edits.push(Edit::SetArticle { sheet, device: id, article: p.typ.clone() });
        }
        if edits.is_empty() {
            return Ok(());
        }
        self.doc.with_schematic(|s| edits.iter().try_for_each(|e| s.apply(e).map(|_| ()))).ok_or("Kein Schema geöffnet.")?.map_err(|e| e.to_string())?;
        self.doc.touch(page);
        Ok(())
    }
}
