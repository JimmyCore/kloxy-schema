//! Create, change, set the status of and delete products.

use super::access::{author, dir_or_default};
use kxcatalog::equipment::evidence::{Fact, Observation};
use kxcatalog::import;
use kxcatalog::model::{valid_id, Connection, Meta, Product, Status};
use kxcatalog::{repository::CatalogEditor, Severity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) fn status_of(s: &str) -> Option<Status> {
    match s.trim().to_lowercase().as_str() {
        "entwurf" | "draft" => Some(Status::Draft),
        "freigegeben" | "freigabe" | "frei" | "released" => Some(Status::Released),
        "abgekuendigt" | "abgekündigt" | "abgekuendigen" | "deprecated" => Some(Status::Deprecated),
        _ => None,
    }
}

/// Input of the product dialog. Empty `id` = new product (the id is built from maker and type); otherwise saving
/// changes this product, starting from the state `version`.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ProductInput {
    pub id: String,
    pub version: Option<u32>,
    pub maker: String,
    pub typ: String,
    /// Id of the aggregate type (or its AKS code)
    pub aggregate_type: String,
    pub article_no: String,
    pub gtin: Option<String>,
    pub order_number: Option<String>,
    pub supplier: String,
    pub price: Option<f64>,
    pub etim: String,
    pub datasheet: String,
    pub data: BTreeMap<String, String>,
    pub signal: String,
    pub supply: String,
    pub va: Option<f64>,
    pub range: String,
    pub symbol: String,
    /// `1:+24 V, 2:GND`
    pub terminals: String,
    /// `None`: draft for new products, otherwise unchanged
    pub status: Option<Status>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence_edit: Option<EvidenceEdit>,
}

/// Only the desktop host can submit a field decision. The author comes
/// from the session. Incoming observations have no review state.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct EvidenceEdit {
    pub add: Vec<Observation>,
    pub review: Vec<Observation>,
}

impl EvidenceEdit {
    fn apply(&self, p: &mut Product, expected: Option<u32>, created: bool) -> Result<(), String> {
        if !crate::users::may(crate::users::Role::Catalog) {
            return Err("Berechtigung für den Katalog fehlt.".into());
        }
        if !created && expected != Some(p.meta.version) {
            return Err("Artikel inzwischen geändert. Bitte neu laden.".into());
        }
        let who = author().0;
        for item in &self.review {
            p.review_observation(item, &who)?;
        }
        for item in self.add.iter().chain(&self.review) {
            if let Fact::Signal { code, .. } = &item.fact {
                if kxmodel::Signal::from_code(code).map(|s| s.code()) != Some(code.as_str()) {
                    return Err(format!("Unbekannter Signalcode {code}."));
                }
            }
        }
        p.observe(self.add.clone())?;
        Ok(())
    }
}

/// Result of saving.
#[derive(Serialize, Clone, Debug)]
pub struct SaveOut {
    pub id: String,
    pub version: u32,
    pub created: bool,
    /// Notes from the check (warnings do not block)
    pub warnings: Vec<String>,
}

/// Input fields of an existing product (starting point for changes by command).
pub fn input_of(p: &Product) -> ProductInput {
    let c = p.connection.clone().unwrap_or_default();
    ProductInput {
        evidence_edit: None,
        id: p.meta.id.clone(),
        version: Some(p.meta.version),
        maker: p.maker.clone(),
        typ: p.typ.clone(),
        aggregate_type: p.aggregate_type.clone(),
        article_no: p.article_no.clone(),
        gtin: Some(p.gtin.clone()),
        order_number: Some(p.order_number.clone()),
        supplier: p.supplier.clone(),
        price: p.price,
        etim: p.etim.clone(),
        datasheet: p.datasheet.clone(),
        data: p.data.clone(),
        signal: c.signal,
        supply: c.supply,
        va: c.va,
        range: c.range,
        symbol: c.symbol,
        terminals: Connection { terminals: c.terminals, ..Default::default() }.terminals_text(),
        status: Some(p.meta.status),
    }
}

/// Saves a new or changed product. Check errors and conflicts (someone was faster) come back as text, and nothing is
/// saved then.
pub fn save_product(dir: Option<&Path>, input: &ProductInput) -> Result<SaveOut, String> {
    if input.evidence_edit.is_some() {
        return Err("Produktbelege im Katalogdialog prüfen.".into());
    }
    save_from_form(dir, input)
}

pub fn save_from_form(dir: Option<&Path>, input: &ProductInput) -> Result<SaveOut, String> {
    let root = dir_or_default(dir);
    save_into(&mut kxcatalog::store::company(&root), input)
}

fn save_into(cat: &mut dyn CatalogEditor, input: &ProductInput) -> Result<SaveOut, String> {
    let (maker, typ) = (input.maker.trim().to_string(), input.typ.trim().to_string());
    if typ.is_empty() {
        return Err("Typ angeben.".into());
    }
    // aggregate type: id, else AKS code; empty = electrical article (contactor, terminal)
    let wanted = input.aggregate_type.trim();
    let type_id = match cat.aggregate_type(wanted) {
        Some(t) => t.meta.id.clone(),
        None if wanted.is_empty() => String::new(),
        None => cat.type_for_code(&wanted.to_uppercase()).map(|t| t.meta.id.clone()).ok_or_else(|| format!("Aggregattyp „{wanted}“ gibt es im Katalog nicht."))?,
    };
    let existing = if input.id.trim().is_empty() { None } else { cat.product(input.id.trim()).cloned() };
    if !input.id.trim().is_empty() && existing.is_none() && input.version.is_some() {
        return Err(format!("Produkt „{}“ gibt es nicht mehr. Bitte neu laden.", input.id.trim()));
    }
    let created = existing.is_none();
    let id = if created {
        if input.id.trim().is_empty() {
            import::product_id(&maker, &typ)
        } else {
            input.id.trim().to_string()
        }
    } else {
        input.id.trim().to_string()
    };
    if !valid_id(&id) || id == "prod.-" {
        return Err(format!("Aus „{maker} {typ}“ lässt sich keine Kennung bilden."));
    }
    let mut p = existing.clone().unwrap_or_else(|| Product {
        meta: Meta::new(&id),
        maker: String::new(),
        typ: String::new(),
        aggregate_type: String::new(),
        article_no: String::new(),
        supplier: String::new(),
        price: None,
        etim: String::new(),
        datasheet: String::new(),
        data: BTreeMap::new(),
        connection: None,
        features: Vec::new(),
        ..Default::default()
    });
    p.maker = maker;
    p.typ = typ;
    p.aggregate_type = type_id;
    p.article_no = input.article_no.trim().to_string();
    if let Some(value) = &input.gtin {
        p.gtin = value.trim().to_string();
    }
    if let Some(value) = &input.order_number {
        p.order_number = value.trim().to_string();
    }
    let key = p.article_key();
    if !key.is_empty() && cat.products().iter().any(|other| other.meta.id != id && key.matches(other)) {
        return Err("GTIN oder Herstellerbestellnummer ist bereits einem anderen Artikel zugeordnet.".into());
    }
    p.supplier = input.supplier.trim().to_string();
    if p.price != input.price {
        p.price_date = if input.price.is_some() { kxcatalog::store::now_iso().chars().take(10).collect() } else { String::new() };
    }
    p.price = input.price;
    p.etim = input.etim.trim().to_string();
    p.datasheet = input.datasheet.trim().to_string();
    p.data = input.data.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    let c = Connection {
        signal: input.signal.trim().to_string(),
        supply: input.supply.trim().to_string(),
        va: input.va,
        range: input.range.trim().to_string(),
        symbol: input.symbol.trim().to_string(),
        terminals: Connection::parse_terminals(&input.terminals),
    };
    p.connection = (!c.is_empty()).then_some(c);
    if let Some(s) = input.status {
        p.meta.status = s;
    }
    if let Some(e) = &input.evidence_edit {
        e.apply(&mut p, input.version, created)?;
    }
    let issues = kxcatalog::check::check_product(cat, &p);
    let errors: Vec<String> = issues.iter().filter(|i| i.severity == Severity::Error).map(|i| i.text.clone()).collect();
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let warnings: Vec<String> = issues.into_iter().filter(|i| i.severity == Severity::Warning).map(|i| i.text).collect();
    let expected = if created { None } else { Some(input.version.unwrap_or(existing.as_ref().map(|e| e.meta.version).unwrap_or(1))) };
    if input.evidence_edit.is_some() && existing.as_ref() == Some(&p) {
        return Ok(SaveOut { id, version: p.meta.version, created: false, warnings });
    }
    let note = if created { "angelegt (Katalog pflegen)" } else { "geändert (Katalog pflegen)" };
    let version = cat.save_product(p, expected, &author(), note).map_err(|e| e.to_string())?;
    Ok(SaveOut { id, version, created, warnings })
}

/// Sets the status of a product (`kind` = `produkt`) or aggregate type (`typ`). Deprecated: `successor` names the replacement.
pub fn set_status(dir: Option<&Path>, kind: &str, id: &str, status: Status, successor: Option<&str>) -> Result<u32, String> {
    let root = dir_or_default(dir);
    change_status(&mut kxcatalog::store::company(&root), kind, id, status, successor)
}

fn change_status(cat: &mut dyn CatalogEditor, kind: &str, id: &str, status: Status, successor: Option<&str>) -> Result<u32, String> {
    let successor = successor.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(s) = &successor {
        let known = if kind == "typ" { cat.aggregate_type(s).is_some() } else { cat.product(s).is_some() };
        if !known {
            return Err(format!("Nachfolger „{s}“ gibt es nicht."));
        }
    }
    match kind {
        "typ" => cat.set_type_status(id, status, successor, &author()).map_err(|e| e.to_string()),
        _ => {
            let Some(mut p) = cat.product(id).cloned() else { return Err(format!("Produkt „{id}“ gibt es nicht.")) };
            let v = p.meta.version;
            p.meta.status = status;
            p.meta.successor = if status == Status::Deprecated { successor } else { None };
            cat.save_product(p, Some(v), &author(), &format!("Status: {}", status.label())).map_err(|e| e.to_string())
        }
    }
}

/// Like [`set_status`], with the status as a word (`entwurf`, `freigegeben`, `abgekuendigt`; also `draft`, `released`, `deprecated`).
pub fn set_status_text(dir: Option<&Path>, kind: &str, id: &str, status: &str, successor: Option<&str>) -> Result<u32, String> {
    let s = status_of(status).ok_or_else(|| format!("Status „{status}“ unbekannt (entwurf, freigegeben, abgekuendigt)."))?;
    set_status(dir, kind, id, s, successor)
}

/// "Deleting" a product: deprecate it (default, projects refer to the id). `hard`: remove the file; only for drafts.
/// Both are in the change log. Returns a message.
pub fn delete_product(dir: Option<&Path>, id: &str, hard: bool, successor: Option<&str>) -> Result<String, String> {
    let root = dir_or_default(dir);
    remove_from(&mut kxcatalog::store::company(&root), id, hard, successor)
}

fn remove_from(cat: &mut dyn CatalogEditor, id: &str, hard: bool, successor: Option<&str>) -> Result<String, String> {
    let Some(p) = cat.product(id).cloned() else { return Err(format!("Produkt „{id}“ gibt es nicht.")) };
    if !hard {
        change_status(cat, "produkt", id, Status::Deprecated, successor)?;
        return Ok(format!("Produkt {id} ist abgekündigt (bleibt für alte Projekte erhalten)."));
    }
    if p.meta.status != Status::Draft {
        return Err(format!("Nur ein Entwurf lässt sich endgültig löschen. „{id}“ ist {}: besser abkündigen.", p.meta.status.label()));
    }
    // log line `v<old>->v0`: removed for good
    cat.remove_product(id, Some(p.meta.version), &author(), "endgültig gelöscht (Katalog pflegen)").map_err(|e| format!("Datei nicht löschbar: {e}"))?;
    Ok(format!("Produkt {id} ist endgültig gelöscht."))
}
