//! Tauri commands of the project panels: project data, company profile, translating, settings, revisions, lists.
//! A thin shell around the core and `kxdocs`. Answers that change the schema carry `gen` and `flags` (like
//! `CommandOut`), so the UI updates its sheets and status bar.

use crate::kern::CoreHandle;
use kxcore::attributes::{AttributesOut, ValueRow};
use kxcore::buildings::{PlantIn, SpaceIn, StructureOut};
use kxcore::documents::{DocumentIn, DocumentsOut};
use kxcore::engineering::ObjectForm;
use kxcore::listdefs::ListLibrary;
use kxcore::listrows::{NewRow, RowTouch, RowsOut};
use kxcore::lists::{SheetOut, TableOut};
use kxcore::listtable::CellsOut;
use kxcore::offers::{OfferIn, OfferView, OffersOut};
use kxcore::parties::{BookOut, PartyRow};
use kxcore::projdata::CompanyInfo;
use kxcore::projecttree::{ObjectLinks, ProjectTreeOut};
use kxcore::solution::ProjectState;
use kxcore::{CommandOut, Flags, Workspace};
use kxdocs::lists::{CellSet, DefEntry, ListData, ListDef, ListKindInfo, ListOverview, Origin, Preview, RowRef};
use kxdocs::project::{ProjectData, ProjectSettings, TransTable};
use kxdocs::revisions::{ChangeRec, RevEdit, RevInfo, RevOut, RevSettings};
use kxdocs::versions::{VerInfo, VerOut};
use kxproject::addressbook::{AddressBook, BookCompany};
use kxproject::{AttributeDef, AttributeOf, Holder, IssuePurpose, ObjectId, OrderStatus, PartyRole};
use kxsdk::api::project::sidecar::Attribute;
use kxsdk::api::project::solution::{Choice, Fact};
use kxsdk::api::standard::company::CompanyProfile;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;

/// Answer of a command that can change the schema, with the state after the change.
#[derive(Serialize)]
pub struct Out<T: Serialize> {
    #[serde(flatten)]
    val: T,
    gen: u64,
    flags: Flags,
}

fn stamp<T: Serialize>(w: &Workspace, val: T) -> Out<T> {
    Out { val, gen: w.doc.gen, flags: w.flags() }
}

fn dir_of(dir: &Option<String>) -> Option<PathBuf> {
    dir.as_ref().filter(|d| !d.trim().is_empty()).map(PathBuf::from)
}

// ---------------------------------------------------------------- project data

#[tauri::command]
pub async fn project_data(core: State<'_, CoreHandle>) -> Result<ProjectData, String> {
    core.call(|c| c.project_data()).await
}

#[tauri::command]
pub async fn project_data_set(core: State<'_, CoreHandle>, attrs: Vec<Attribute>, apply: bool) -> Result<CommandOut, String> {
    core.call(move |c| c.project_data_set(attrs, apply)).await
}

// ---------------------------------------------------------------- the project of the schematic (.kxp)

#[tauri::command]
pub async fn project_state(core: State<'_, CoreHandle>) -> Result<ProjectState, String> {
    core.call(|c| c.project_state()).await
}

#[tauri::command]
pub async fn project_create(core: State<'_, CoreHandle>) -> Result<CommandOut, String> {
    core.call(|c| c.project_create()).await
}

#[tauri::command]
pub async fn project_add_to(core: State<'_, CoreHandle>, file: String) -> Result<CommandOut, String> {
    core.call(move |c| c.project_add_to(Path::new(&file))).await
}

#[tauri::command]
pub async fn project_resolve(core: State<'_, CoreHandle>, fact: Fact, choice: Choice) -> Result<CommandOut, String> {
    core.call(move |c| c.project_resolve(&fact, choice)).await
}

#[tauri::command]
pub async fn project_own_resolve(core: State<'_, CoreHandle>, key: String, choice: Choice) -> Result<CommandOut, String> {
    core.call(move |c| c.project_own_resolve(&key, choice)).await
}

// ---------------------------------------------------------------- address book and parties

#[tauri::command]
pub async fn address_book(core: State<'_, CoreHandle>) -> Result<AddressBook, String> {
    core.call_r(|c| c.address_book()).await
}

/// Adds (`key` empty) or changes a company of the address book; the open project follows.
#[tauri::command]
pub async fn address_book_set(core: State<'_, CoreHandle>, key: String, company: BookCompany) -> Result<BookOut, String> {
    core.call_r(move |c| c.address_book_set(&key, company)).await
}

#[tauri::command]
pub async fn address_book_remove(core: State<'_, CoreHandle>, key: String) -> Result<BookOut, String> {
    core.call_r(move |c| c.address_book_remove(&key)).await
}

/// Reads companies and people from a vCard, CSV or Excel file into the address book.
#[tauri::command]
pub async fn address_book_import(core: State<'_, CoreHandle>, file: String) -> Result<BookOut, String> {
    core.call_r(move |c| c.address_book_import(Path::new(&file))).await
}

#[tauri::command]
pub async fn project_parties(core: State<'_, CoreHandle>) -> Result<Vec<PartyRow>, String> {
    core.call(|c| c.project_parties()).await
}

/// Adds a company of the address book in a role to the open project (one undo step).
#[tauri::command]
pub async fn project_party_add(core: State<'_, CoreHandle>, role: PartyRole, company: String, contacts: Vec<String>) -> Result<CommandOut, String> {
    core.call(move |c| c.project_party_add(role, &company, &contacts)).await
}

#[tauri::command]
pub async fn project_party_remove(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.project_party_remove(id)).await
}

/// The building structure, plants and trades of the open project.
#[tauri::command]
pub async fn project_structure(core: State<'_, CoreHandle>) -> Result<StructureOut, String> {
    core.call(|c| c.project_structure()).await
}

/// Adds or changes a part of the building structure (one undo step).
#[tauri::command]
pub async fn project_space_set(core: State<'_, CoreHandle>, id: Option<ObjectId>, space: SpaceIn) -> Result<CommandOut, String> {
    core.call(move |c| c.project_space_set(id, space)).await
}

#[tauri::command]
pub async fn project_space_remove(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.project_space_remove(id)).await
}

/// Reads the building structure of an IFC file (one undo step).
#[tauri::command]
pub async fn project_import_ifc(core: State<'_, CoreHandle>, path: String) -> Result<CommandOut, String> {
    core.call(move |c| c.project_import_ifc(Path::new(&path))).await
}

/// Makes buildings, floors and rooms locations `++` (one undo step).
#[tauri::command]
pub async fn project_locations_from(core: State<'_, CoreHandle>, spaces: Vec<ObjectId>) -> Result<CommandOut, String> {
    core.call(move |c| c.project_locations_from(&spaces)).await
}

/// Adds or changes a plant (one undo step).
#[tauri::command]
pub async fn project_plant_set(core: State<'_, CoreHandle>, id: Option<ObjectId>, plant: PlantIn) -> Result<CommandOut, String> {
    core.call(move |c| c.project_plant_set(id, plant)).await
}

#[tauri::command]
pub async fn project_plant_remove(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.project_plant_remove(id)).await
}

// ---------------------------------------------------------------- attributes

/// The attributes the company defines.
#[tauri::command]
pub async fn company_attributes(core: State<'_, CoreHandle>) -> Result<AttributesOut, String> {
    core.call_r(|c| c.company_attributes()).await
}

/// Adds (`old` none) or changes an attribute of the company; the open project follows.
#[tauri::command]
pub async fn company_attribute_set(core: State<'_, CoreHandle>, old: Option<(AttributeOf, String)>, def: AttributeDef) -> Result<AttributesOut, String> {
    core.call_r(move |c| c.company_attribute_set(old, def)).await
}

#[tauri::command]
pub async fn company_attribute_remove(core: State<'_, CoreHandle>, of: AttributeOf, key: String) -> Result<AttributesOut, String> {
    core.call_r(move |c| c.company_attribute_remove(of, &key)).await
}

/// The attributes `holder` (`project` or an object) can hold in the open project, with its values.
#[tauri::command]
pub async fn attribute_values(core: State<'_, CoreHandle>, holder: Holder) -> Result<Vec<ValueRow>, String> {
    core.call(move |c| c.attribute_values(holder)).await
}

/// Sets a value from what the user typed; empty clears it (one undo step).
#[tauri::command]
pub async fn attribute_value_set(core: State<'_, CoreHandle>, holder: Holder, attribute: ObjectId, text: String) -> Result<CommandOut, String> {
    core.call(move |c| c.attribute_value_set(holder, attribute, &text)).await
}

// ---------------------------------------------------------------- offers

/// The objects of the open project by kind, for the project tree.
#[tauri::command]
pub async fn project_tree(core: State<'_, CoreHandle>) -> Result<ProjectTreeOut, String> {
    core.call(|c| c.project_tree()).await
}

/// What an object refers to and what refers to it.
#[tauri::command]
pub async fn object_links(core: State<'_, CoreHandle>, id: ObjectId) -> Result<ObjectLinks, String> {
    core.call(move |c| c.object_links(id)).await
}

/// The documents and issues of the open project.
#[tauri::command]
pub async fn documents(core: State<'_, CoreHandle>) -> Result<DocumentsOut, String> {
    core.call(|c| c.documents()).await
}

/// A document per sheet of the open schematic, and the others follow their sheet (one undo step).
#[tauri::command]
pub async fn documents_sync(core: State<'_, CoreHandle>) -> Result<CommandOut, String> {
    core.call(|c| c.documents_sync()).await
}

#[tauri::command]
pub async fn document_set(core: State<'_, CoreHandle>, id: ObjectId, document: DocumentIn) -> Result<CommandOut, String> {
    core.call(move |c| c.document_set(id, document)).await
}

/// A document without a sheet (report, function description), held like a sheet (one undo step).
#[tauri::command]
pub async fn document_add(core: State<'_, CoreHandle>, document: DocumentIn) -> Result<CommandOut, String> {
    core.call(move |c| c.document_add(document)).await
}

/// Removes a document without a sheet that was never issued (one undo step).
#[tauri::command]
pub async fn document_remove(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.document_remove(id)).await
}

/// Issues documents to a party with the revision they have now (one undo step).
#[tauri::command]
pub async fn issue_new(core: State<'_, CoreHandle>, to: ObjectId, purpose: IssuePurpose, documents: Vec<ObjectId>) -> Result<CommandOut, String> {
    core.call(move |c| c.issue_new(to, purpose, &documents)).await
}

#[tauri::command]
pub async fn issue_remove(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.issue_remove(id)).await
}

/// The offers of the open project and what a position can refer to.
#[tauri::command]
pub async fn offers(core: State<'_, CoreHandle>) -> Result<OffersOut, String> {
    core.call(|c| c.offers()).await
}

/// One offer with its values now, sums and differences to the schematic.
#[tauri::command]
pub async fn offer(core: State<'_, CoreHandle>, id: ObjectId) -> Result<OfferView, String> {
    core.call_r(move |c| c.offer(id)).await
}

#[tauri::command]
pub async fn offer_new(core: State<'_, CoreHandle>, customer: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.offer_new(customer)).await
}

/// Changes the head and positions of a draft (one undo step).
#[tauri::command]
pub async fn offer_set(core: State<'_, CoreHandle>, id: ObjectId, offer: OfferIn) -> Result<CommandOut, String> {
    core.call(move |c| c.offer_set(id, offer)).await
}

/// Adds a position per plant and article of the schematic the draft does not have yet.
#[tauri::command]
pub async fn offer_from_model(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.offer_from_model(id)).await
}

/// Sends a draft: quantities and prices are frozen.
#[tauri::command]
pub async fn offer_send(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.offer_send(id)).await
}

#[tauri::command]
pub async fn offer_decide(core: State<'_, CoreHandle>, id: ObjectId, accepted: bool) -> Result<CommandOut, String> {
    core.call(move |c| c.offer_decide(id, accepted)).await
}

#[tauri::command]
pub async fn offer_new_version(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.offer_new_version(id)).await
}

#[tauri::command]
pub async fn offer_remove(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.offer_remove(id)).await
}

// ---------------------------------------------------------------- orders and ERP

/// Makes an accepted offer an order (one undo step).
#[tauri::command]
pub async fn order_from_offer(core: State<'_, CoreHandle>, offer: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.order_from_offer(offer)).await
}

/// What changed since the offer of an order was sent, as a change order (one undo step).
#[tauri::command]
pub async fn change_order_from_offer(core: State<'_, CoreHandle>, offer: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.change_order_from_offer(offer)).await
}

#[tauri::command]
pub async fn order_status(core: State<'_, CoreHandle>, id: ObjectId, status: OrderStatus) -> Result<CommandOut, String> {
    core.call(move |c| c.order_status(id, status)).await
}

#[tauri::command]
pub async fn order_remove(core: State<'_, CoreHandle>, id: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.order_remove(id)).await
}

/// Writes the orders of the project to the ERP folder of the company.
#[tauri::command]
pub async fn erp_write_orders(core: State<'_, CoreHandle>) -> Result<String, String> {
    core.call_r(|c| c.erp_write_orders()).await
}

/// Takes the customers of the ERP folder into the address book.
#[tauri::command]
pub async fn erp_read_customers(core: State<'_, CoreHandle>) -> Result<BookOut, String> {
    core.call_r(|c| c.erp_read_customers()).await
}

// ---------------------------------------------------------------- company profile

#[tauri::command]
pub async fn company_info(core: State<'_, CoreHandle>, dir: Option<String>) -> Result<CompanyInfo, String> {
    core.call(move |c| c.doc.company_info(dir_of(&dir).as_deref())).await
}

#[tauri::command]
pub async fn company_save(core: State<'_, CoreHandle>, profile: CompanyProfile, dir: Option<String>) -> Result<(), String> {
    core.call_r(move |_| kxcore::projdata::company_save(&profile, dir_of(&dir).as_deref())).await
}

#[tauri::command]
pub async fn company_set_logo(core: State<'_, CoreHandle>, png: String, dir: Option<String>) -> Result<String, String> {
    core.call_r(move |_| kxcore::projdata::company_set_logo(Path::new(&png), dir_of(&dir).as_deref())).await
}

#[tauri::command]
pub async fn company_apply(core: State<'_, CoreHandle>, dir: Option<String>) -> Result<CommandOut, String> {
    core.call(move |c| c.company_apply(dir_of(&dir).as_deref())).await
}

/// Changes the company folder for good (empty: default folder). The UI remembers it and calls this on start.
#[tauri::command(async)]
pub fn company_set_dir(dir: Option<String>) {
    kxcore::projdata::set_company_dir(dir_of(&dir));
}

// ---------------------------------------------------------------- translating

#[tauri::command]
pub async fn translation_tables(core: State<'_, CoreHandle>) -> Result<Vec<TransTable>, String> {
    core.call(|_| kxcore::projtrans::translation_tables()).await
}

#[derive(Serialize)]
pub struct TransOut {
    message: String,
    language: String,
    replaced: usize,
    unknown: usize,
    unknown_sample: Vec<String>,
    /// texts the table does not know (only with „fehlend“)
    missing: Vec<String>,
    /// written file (CSV or PDF)
    file: Option<String>,
    changed: Vec<i64>,
    gen: u64,
    flags: Flags,
}

/// `which`: path, short name or language of the table. `action`: `ersetzen`, `zurueck`, `fehlend` (saved as CSV with
/// `target`) or `pdf` (`target` is the PDF file; the schema stays as it is).
#[tauri::command]
pub async fn translate_run(core: State<'_, CoreHandle>, which: String, action: String, target: Option<String>) -> Result<TransOut, String> {
    core.call_r(move |c| -> Result<TransOut, String> {
        let (info, table) = c.translation_find(&which)?;
        let mut o = TransOut {
            message: String::new(),
            language: info.language.clone(),
            replaced: 0,
            unknown: 0,
            unknown_sample: vec![],
            missing: vec![],
            file: None,
            changed: vec![],
            gen: 0,
            flags: c.flags(),
        };
        match action.as_str() {
            "ersetzen" | "zurueck" => {
                let back = action == "zurueck";
                let r = c.doc.translate_apply(&table, back)?;
                o.replaced = r.replaced;
                o.unknown = r.unknown;
                o.unknown_sample = r.unknown_sample;
                if r.replaced > 0 {
                    o.changed = c.doc.page_nums();
                    o.message = format!("{} Texte {} ({}), {} Texte unbekannt.", r.replaced, if back { "zurückübersetzt" } else { "übersetzt" }, info.language, r.unknown);
                } else {
                    o.message = format!("Übersetzen ({}): nichts zu ersetzen, {} Texte unbekannt.", info.language, r.unknown);
                }
            }
            "fehlend" => {
                let list = c.doc.translate_missing(&table)?;
                if let Some(f) = target.as_ref().filter(|t| !t.trim().is_empty()) {
                    let mut text = String::from("\u{feff}");
                    for r in std::iter::once(vec!["Deutsch".to_string(), info.language.clone()]).chain(list.iter().map(|t| vec![t.clone(), String::new()])) {
                        text.push_str(&r.iter().map(|x| kxcatalog::pricelist::csv_field(x)).collect::<Vec<_>>().join(";"));
                        text.push_str("\r\n");
                    }
                    std::fs::write(f, text).map_err(|e| format!("CSV konnte nicht geschrieben werden: {e}"))?;
                    o.file = Some(f.clone());
                    o.message = format!("{} fehlende Texte nach {f} geschrieben.", list.len());
                } else {
                    o.message = format!("{} Texte kennt die Tabelle {} nicht.", list.len(), info.language);
                }
                o.missing = list;
            }
            "pdf" => {
                let f = target.filter(|t| !t.trim().is_empty()).ok_or("Für das PDF fehlt die Zieldatei.")?;
                let n = c.doc.translate_export_pdf(&table, Path::new(&f))?;
                o.message = format!("PDF ({}) exportiert: {n} Blätter nach {f}.", info.language);
                o.file = Some(f);
            }
            other => return Err(format!("Unbekannte Aktion „{other}“.")),
        }
        o.gen = c.doc.gen;
        o.flags = c.flags();
        Ok(o)
    })
    .await
}

// ---------------------------------------------------------------- settings

#[tauri::command]
pub async fn project_settings(core: State<'_, CoreHandle>) -> Result<ProjectSettings, String> {
    core.call(|c| c.doc.project_settings()).await
}

#[tauri::command]
pub async fn project_settings_set(core: State<'_, CoreHandle>, changes: Vec<(String, String)>) -> Result<CommandOut, String> {
    core.call(move |c| c.project_settings_set(&changes)).await
}

// ---------------------------------------------------------------- versions (revision tree)

#[tauri::command]
pub async fn versions(core: State<'_, CoreHandle>) -> Result<VerInfo, String> {
    core.call(|c| c.doc.versions()).await
}

#[tauri::command]
pub async fn ver_save(core: State<'_, CoreHandle>, message: String) -> Result<Out<VerOut>, String> {
    core.call_r(move |c| c.ver_save(&message).map(|r| stamp(c, r))).await
}

#[tauri::command]
pub async fn ver_restore(core: State<'_, CoreHandle>, id: String) -> Result<Out<VerOut>, String> {
    core.call_r(move |c| c.ver_restore(&id).map(|r| stamp(c, r))).await
}

// ---------------------------------------------------------------- revisions

fn rev<F: FnOnce(&mut Workspace) -> Result<RevOut, String>>(c: &mut Workspace, f: F) -> Result<Out<RevOut>, String> {
    let r = f(c)?;
    Ok(stamp(c, r))
}

#[tauri::command]
pub async fn revisions(core: State<'_, CoreHandle>) -> Result<RevInfo, String> {
    core.call(|c| c.doc.revisions()).await
}

#[tauri::command]
pub async fn rev_entries(core: State<'_, CoreHandle>, id: String) -> Result<Vec<ChangeRec>, String> {
    core.call(move |c| c.doc.rev_entries(&id)).await
}

#[tauri::command]
pub async fn rev_start(core: State<'_, CoreHandle>) -> Result<Out<RevOut>, String> {
    core.call_r(|c| rev(c, |c| c.rev_start())).await
}

#[tauri::command]
pub async fn rev_new(core: State<'_, CoreHandle>, title: String, date: Option<String>, author: Option<String>) -> Result<Out<RevOut>, String> {
    core.call_r(move |c| rev(c, |c| c.doc.rev_new(&title, date.as_deref(), author.as_deref()))).await
}

#[tauri::command]
pub async fn rev_recover(core: State<'_, CoreHandle>) -> Result<Out<RevOut>, String> {
    core.call_r(|c| rev(c, |c| c.rev_recover())).await
}

#[tauri::command]
pub async fn rev_reopen(core: State<'_, CoreHandle>) -> Result<Out<RevOut>, String> {
    core.call_r(|c| rev(c, |c| c.doc.rev_reopen())).await
}

#[tauri::command]
pub async fn rev_advance(core: State<'_, CoreHandle>) -> Result<Out<RevOut>, String> {
    core.call_r(|c| rev(c, |c| c.doc.rev_advance())).await
}

#[tauri::command]
pub async fn rev_refresh(core: State<'_, CoreHandle>) -> Result<Out<RevOut>, String> {
    core.call_r(|c| rev(c, |c| c.doc.rev_refresh())).await
}

#[tauri::command]
pub async fn rev_release(core: State<'_, CoreHandle>, reason: Option<String>, workshop: Option<bool>) -> Result<Out<RevOut>, String> {
    core.call_r(move |c| rev(c, |c| c.release_revision(reason.as_deref(), workshop.unwrap_or(false)))).await
}

#[tauri::command]
pub async fn rev_workshop(core: State<'_, CoreHandle>, id: String, path: String) -> Result<(), String> {
    core.call_r(move |c| c.doc.export_workshop(&id, std::path::Path::new(&path))).await
}

#[tauri::command]
pub async fn rev_write_fields(core: State<'_, CoreHandle>, include_open: bool) -> Result<Out<RevOut>, String> {
    core.call_r(move |c| rev(c, |c| c.doc.rev_write_fields(include_open))).await
}

#[tauri::command]
pub async fn rev_add_manual(core: State<'_, CoreHandle>, page: i64, text: String) -> Result<Out<RevOut>, String> {
    core.call_r(move |c| rev(c, |c| c.doc.rev_add_manual(page, &text, None))).await
}

#[tauri::command]
pub async fn rev_edit(core: State<'_, CoreHandle>, id: String, edit: RevEdit) -> Result<Out<RevOut>, String> {
    core.call_r(move |c| rev(c, |c| c.doc.rev_edit(&id, edit))).await
}

#[tauri::command]
pub async fn rev_settings_set(core: State<'_, CoreHandle>, settings: RevSettings) -> Result<Out<RevOut>, String> {
    core.call_r(move |c| rev(c, |c| c.doc.rev_settings_set(settings))).await
}

// ---------------------------------------------------------------- lists

#[tauri::command]
pub fn list_kinds() -> Vec<ListKindInfo> {
    kxdocs::lists::list_kinds()
}

#[tauri::command]
pub async fn list_overview(core: State<'_, CoreHandle>) -> Result<ListOverview, String> {
    core.call(|c| c.doc.list_overview()).await
}

#[derive(Serialize)]
pub struct RebuildOut {
    message: String,
    changed: Vec<i64>,
    overview: ListOverview,
}

#[tauri::command]
pub async fn list_rebuild(core: State<'_, CoreHandle>) -> Result<Out<RebuildOut>, String> {
    core.call_r(|c| -> Result<Out<RebuildOut>, String> {
        let (n, overview) = c.doc.list_rebuild()?;
        let changed = if n > 0 { c.doc.page_nums() } else { vec![] };
        let message = if n > 0 { format!("Listen neu aufgebaut ({n} Änderungen).") } else { "Listen: die Zeilen stimmen schon.".to_string() };
        Ok(stamp(c, RebuildOut { message, changed, overview }))
    })
    .await
}

#[tauri::command]
pub async fn list_templates(core: State<'_, CoreHandle>, family: String) -> Result<Vec<String>, String> {
    core.call(move |c| c.doc.list_templates(&family).into_iter().map(|p| p.display().to_string()).collect()).await
}

#[tauri::command]
pub async fn list_add_sheet(core: State<'_, CoreHandle>, kind: String, num: Option<i64>, title: Option<String>, template: Option<String>) -> Result<Out<SheetOut>, String> {
    core.call_r(move |c| -> Result<Out<SheetOut>, String> {
        let r = c.list_add_sheet(&kind, num, title.as_deref(), dir_of(&template).as_deref())?;
        Ok(stamp(c, r))
    })
    .await
}

#[tauri::command]
pub async fn list_export_csv(core: State<'_, CoreHandle>, kind: String, path: String) -> Result<usize, String> {
    core.call_r(move |c| c.doc.list_export_csv(&kind, Path::new(&path))).await
}

/// A list as a table with the references of the rows (tab „Listen“).
#[tauri::command]
pub async fn list_table(core: State<'_, CoreHandle>, kind: String) -> Result<ListData, String> {
    core.call_r(move |c| c.doc.table_data(&kind)).await
}

#[derive(Serialize)]
pub struct ListSetOut {
    message: String,
    changed: Vec<i64>,
}

/// Devices the open AI proposal changed: the grid shows their rows in the AI colour.
/// The lists the project sees, presets and fields, for the list editor.
#[tauri::command]
pub async fn list_library(core: State<'_, CoreHandle>) -> Result<ListLibrary, String> {
    core.call(move |c| c.doc.list_library()).await
}

/// A definition being edited, run on the open project.
#[tauri::command]
pub async fn list_preview(core: State<'_, CoreHandle>, def: ListDef) -> Result<Preview, String> {
    core.call_r(move |c| c.doc.list_preview(&def)).await
}

/// Saves a list definition for the company or the project.
#[tauri::command]
pub async fn list_def_save(core: State<'_, CoreHandle>, def: ListDef, origin: Origin) -> Result<Vec<DefEntry>, String> {
    core.call_r(move |c| c.doc.list_def_save(&def, origin)).await
}

/// Removes a list definition of the company or the project.
#[tauri::command]
pub async fn list_def_remove(core: State<'_, CoreHandle>, id: String, origin: Origin) -> Result<Vec<DefEntry>, String> {
    core.call_r(move |c| c.doc.list_def_remove(&id, origin)).await
}

#[tauri::command]
pub async fn list_ai_syms(core: State<'_, CoreHandle>) -> Result<Vec<kxmodel::PlacementId>, String> {
    core.call(move |c| c.doc.proposal_placements()).await
}

#[derive(Serialize)]
pub struct CellsSetOut {
    #[serde(flatten)]
    out: CellsOut,
    changed: Vec<i64>,
}

/// Sets cells of the list grid (a typed value, a paste, a fill, a replace): one undo step, checked by the rules. A cell
/// that cannot be set changes nothing and comes back with the reason, unless `valid_only`.
#[tauri::command]
pub async fn list_set_cells(core: State<'_, CoreHandle>, cells: Vec<CellSet>, valid_only: bool) -> Result<Out<CellsSetOut>, String> {
    core.call_r(move |c| -> Result<Out<CellsSetOut>, String> {
        let out = c.list_set_cells(&cells, valid_only)?;
        let changed = if out.set > 0 { c.doc.page_nums() } else { vec![] };
        Ok(stamp(c, CellsSetOut { out, changed }))
    })
    .await
}

/// The cable core of the conductors of the wire pieces `ids` on sheet `page` (`-W1:3`; empty takes it off): one undo
/// step, as the cell of the connection list.
#[tauri::command]
pub async fn wire_set_core(core: State<'_, CoreHandle>, page: i64, ids: Vec<kxmodel::ElementId>, value: String) -> Result<Out<ListSetOut>, String> {
    core.call_r(move |c| -> Result<Out<ListSetOut>, String> {
        let message = c.wire_set_core(page, &ids, &value)?;
        Ok(stamp(c, ListSetOut { message, changed: vec![page] }))
    })
    .await
}

#[derive(Serialize)]
pub struct RowsSetOut {
    #[serde(flatten)]
    out: RowsOut,
    changed: Vec<i64>,
}

/// Adds a row to a list: a cable not drawn yet (one undo step; only in kloxy projects).
#[tauri::command]
pub async fn list_row_add(core: State<'_, CoreHandle>, kind: String, row: NewRow) -> Result<Out<RowsSetOut>, String> {
    core.call_r(move |c| -> Result<Out<RowsSetOut>, String> {
        let out = c.doc.list_row_add(&kind, &row)?;
        Ok(stamp(c, RowsSetOut { out, changed: vec![] }))
    })
    .await
}

/// The properties of a project article or data point, for its form; its fields are set like cells of a list.
#[tauri::command]
pub async fn project_object_form(core: State<'_, CoreHandle>, object: ObjectId) -> Result<ObjectForm, String> {
    core.call_r(move |c| c.doc.project_object_form(object)).await
}

/// Renames the cable of a row of a list; every view follows (one undo step; only in kloxy projects).
#[tauri::command]
pub async fn list_row_rename(core: State<'_, CoreHandle>, kind: String, row: RowRef, tag: String) -> Result<Out<RowsSetOut>, String> {
    core.call_r(move |c| -> Result<Out<RowsSetOut>, String> {
        let out = c.doc.list_row_rename(&kind, &row, &tag)?;
        Ok(stamp(c, RowsSetOut { out, changed: c.doc.page_nums() }))
    })
    .await
}

/// What deleting rows of a list touches on the sheets, to ask before.
#[tauri::command]
pub async fn list_rows_touch(core: State<'_, CoreHandle>, kind: String, refs: Vec<RowRef>) -> Result<Vec<RowTouch>, String> {
    core.call_r(move |c| c.doc.list_rows_touch(&kind, &refs)).await
}

/// Deletes rows of a list with what shows them on the sheets (one undo step; only in kloxy projects).
#[tauri::command]
pub async fn list_rows_delete(core: State<'_, CoreHandle>, kind: String, refs: Vec<RowRef>) -> Result<Out<RowsSetOut>, String> {
    core.call_r(move |c| -> Result<Out<RowsSetOut>, String> {
        let out = c.doc.list_rows_delete(&kind, &refs)?;
        Ok(stamp(c, RowsSetOut { out, changed: c.doc.page_nums() }))
    })
    .await
}

/// Appends list sheets until the rows fit.
#[tauri::command]
pub async fn list_fill(core: State<'_, CoreHandle>, kind: Option<String>) -> Result<Out<SheetOut>, String> {
    core.call_r(move |c| -> Result<Out<SheetOut>, String> {
        let r = c.list_fill(kind.as_deref())?;
        Ok(stamp(c, r))
    })
    .await
}

/// Lists as an Excel file, each one a worksheet.
#[tauri::command]
pub async fn list_export_xlsx(core: State<'_, CoreHandle>, kinds: Vec<String>, path: String) -> Result<usize, String> {
    core.call_r(move |c| c.doc.list_export_xlsx(&kinds, Path::new(&path))).await
}

/// Terminal plan by strip and number (`false`) or as inserted (`true`).
#[tauri::command]
pub async fn list_terminal_order(core: State<'_, CoreHandle>, ewf: bool) -> Result<Out<ListSetOut>, String> {
    core.call_r(move |c| -> Result<Out<ListSetOut>, String> {
        let message = c.doc.list_set_terminal_order(ewf)?;
        Ok(stamp(c, ListSetOut { message, changed: c.doc.page_nums() }))
    })
    .await
}

/// Is the terminal plan sorted by strip and number?
#[tauri::command]
pub async fn list_terminals_sorted(core: State<'_, CoreHandle>) -> Result<bool, String> {
    core.call(|c| c.doc.list_terminals_sorted()).await
}

#[tauri::command]
pub async fn list_write(core: State<'_, CoreHandle>, kind: String) -> Result<Out<TableOut>, String> {
    core.call_r(move |c| -> Result<Out<TableOut>, String> {
        let r = c.list_write(&kind)?;
        Ok(stamp(c, r))
    })
    .await
}

// ---------------------------------------------------------------- Tables of the engineering objects

/// The tables of the engineering objects (plants, aggregates, data points, bus segments, bus devices, stations).
#[tauri::command]
pub async fn engineering_trace(core: State<'_, CoreHandle>, source: ObjectId) -> Result<serde_json::Value, String> {
    core.call_r(move |c| c.desktop_equipment_trace(source)).await
}

#[tauri::command]
pub async fn engineering_tables(core: State<'_, CoreHandle>) -> Result<Vec<kxcore::engineering_tables::TableKind>, String> {
    core.call(|c| c.doc.engineering_tables()).await
}

/// One table with its columns and rows for the open schematic.
#[tauri::command]
pub async fn engineering_table(core: State<'_, CoreHandle>, kind: String) -> Result<kxcore::engineering_tables::TableOut, String> {
    core.call_r(move |c| c.doc.engineering_table(&kind)).await
}

/// Sets cells in one undo step.
#[tauri::command]
pub async fn engineering_cells(core: State<'_, CoreHandle>, cells: Vec<kxcore::engineering_tables::CellIn>) -> Result<CommandOut, String> {
    core.call(move |c| c.engineering_cells(cells)).await
}

/// Adds one object per row (cells as key and text) in one undo step.
#[tauri::command]
pub async fn engineering_rows(core: State<'_, CoreHandle>, kind: String, rows: Vec<Vec<(String, String)>>) -> Result<CommandOut, String> {
    core.call(move |c| c.engineering_rows(&kind, rows)).await
}

/// Removes rows in one undo step.
#[tauri::command]
pub async fn engineering_remove(core: State<'_, CoreHandle>, ids: Vec<ObjectId>) -> Result<CommandOut, String> {
    core.call(move |c| c.engineering_remove(ids)).await
}

/// Copies a plant with what hangs on it.
#[tauri::command]
pub async fn engineering_copy(core: State<'_, CoreHandle>, plant: ObjectId, code: String, name: String) -> Result<CommandOut, String> {
    core.call(move |c| c.engineering_copy(plant, &code, &name)).await
}

/// Writes the tables to an Excel workbook, or one table (`kind`) to CSV.
#[tauri::command]
pub async fn engineering_export(core: State<'_, CoreHandle>, path: String, kind: Option<String>) -> Result<String, String> {
    core.call_r(move |c| c.doc.engineering_export(Path::new(&path), kind.as_deref())).await
}

/// Reads the sheets of a file and guesses what each one holds.
#[tauri::command]
pub async fn engineering_import_read(core: State<'_, CoreHandle>, path: String) -> Result<kxcore::engineering_tables::ImportRead, String> {
    core.call_r(move |c| c.doc.engineering_import_read(Path::new(&path))).await
}

/// Takes the chosen sheets of a file over in one undo step.
#[tauri::command]
pub async fn engineering_import(core: State<'_, CoreHandle>, path: String, specs: Vec<kxcore::engineering_tables::SheetSpec>) -> Result<CommandOut, String> {
    core.call(move |c| c.engineering_import(Path::new(&path), &specs)).await
}

/// The plant types of the company catalog that are offered for new work.
#[tauri::command]
pub async fn engineering_plant_types(core: State<'_, CoreHandle>) -> Result<Vec<kxcore::engineering_plants::PlantTypeOut>, String> {
    core.call(|c| c.doc.engineering_plant_types()).await
}

/// Makes a plant of a plant type with its options, its data points derived.
#[tauri::command]
pub async fn engineering_plant_make(core: State<'_, CoreHandle>, input: kxcore::engineering_plants::NewPlantIn) -> Result<CommandOut, String> {
    core.call(move |c| c.engineering_make(&input)).await
}

/// Derives the data points, bus devices and consumers a plant lacks.
#[tauri::command]
pub async fn engineering_plant_derive(core: State<'_, CoreHandle>, plant: ObjectId) -> Result<CommandOut, String> {
    core.call(move |c| c.engineering_derive(plant)).await
}

/// What a plant still lacks.
#[tauri::command]
pub async fn engineering_missing(core: State<'_, CoreHandle>, plant: ObjectId) -> Result<Vec<kxcore::engineering_plants::MissingOut>, String> {
    core.call_r(move |c| c.doc.engineering_missing(plant)).await
}

#[tauri::command]
pub async fn generation_overview(core: State<'_, CoreHandle>) -> Result<serde_json::Value, String> {
    core.call_r(|c| {
        let doc = &c.doc;
        let plants = doc.engineering_plant_states();
        let blockers: std::collections::BTreeMap<_, _> =
            plants.iter().filter(|row| row.state == kxcore::insert::PlantState::Generated).filter_map(|row| doc.engineering_release_blocker(row).map(|reason| (&row.code, reason))).collect();
        Ok(serde_json::json!({"plants":plants,"blockers":blockers,"coverage":doc.engineering_typical_coverage()?,
            "segments":doc.engineering_segments(),"plan":doc.engineering_sheet_plan()?,"bus":doc.engineering_bus_check()?,"addresses":doc.engineering_address_list()?}))
    })
    .await
}

#[tauri::command]
pub async fn generation_capture(core: State<'_, CoreHandle>, name: String, aggregate: Option<ObjectId>, signature: String) -> Result<kxcore::engineering_typicals::SavedTypical, String> {
    core.call_r(move |c| c.capture_selection(&name, aggregate, &signature)).await
}

#[tauri::command]
pub async fn generation_preview(core: State<'_, CoreHandle>, code: Option<String>) -> Result<serde_json::Value, String> {
    core.call_r(move |c| c.generation_preview(code.as_deref())).await
}

#[tauri::command]
pub async fn generation_run(core: State<'_, CoreHandle>, code: Option<String>, directory: Option<String>, token: String) -> Result<serde_json::Value, String> {
    core.call_r(move |c| {
        if !kxcore::users::may(kxcore::users::Role::Draw) {
            return Err("Keine Zeichenberechtigung.".into());
        }
        c.check_generation_preview(code.as_deref(), &token)?;
        if let Some(code) = code {
            let row = c.doc.engineering_plant_states().into_iter().find(|r| r.code == code).ok_or("Anlage wurde entfernt.")?;
            if row.lacking > 0 {
                return Err(format!("{} Angaben fehlen noch.", row.lacking));
            }
            let run = if row.parts > 0 { c.engineering_regenerate(&code)? } else { c.engineering_generate(&code)? };
            let review = c.doc.generation_review(row.plant, &code, Some(&run));
            Ok(serde_json::json!({"plants":[{"code":code,"done":run,"review":review}],"changed":c.doc.page_nums(),"gen":c.doc.gen,"flags":c.flags()}))
        } else {
            let mut run = c.engineering_generate_project()?;
            if let Some(directory) = directory {
                run.findings.push(match c.doc.engineering_run_bundle(std::path::Path::new(&directory), Some(&run)) {
                    Ok(path) => format!("Listen gespeichert in {}", path.display()),
                    Err(e) => format!("Listenexport unvollständig · {e}"),
                });
            }
            Ok(serde_json::json!({"plants":run.plants,"findings":run.findings,"bus":run.bus,"overviews":run.overviews,"changed":c.doc.page_nums(),"gen":c.doc.gen,"flags":c.flags()}))
        }
    })
    .await
}

#[tauri::command]
pub async fn generation_takeover(core: State<'_, CoreHandle>) -> Result<kxcore::engineering::Takeover, String> {
    core.call_r(|c| {
        if !kxcore::users::may(kxcore::users::Role::Draw) {
            return Err("Keine Zeichenberechtigung.".into());
        }
        c.engineering_takeover()
    })
    .await
}

#[tauri::command]
pub async fn generation_update(core: State<'_, CoreHandle>, code: Option<String>, segment: Option<ObjectId>, renumber: bool) -> Result<String, String> {
    core.call_r(move |c| {
        if !kxcore::users::may(kxcore::users::Role::Draw) {
            return Err("Keine Zeichenberechtigung.".into());
        }
        match (code, segment) {
            (Some(code), None) => {
                c.doc.engineering_release(&code)?;
                Ok(format!("Anlage {code} freigegeben."))
            }
            (None, Some(id)) => c.doc.engineering_bus_order(id, renumber),
            _ => Err("Anlage oder Segment wählen.".into()),
        }
    })
    .await
}

use kxcore::functions::{Book as FunctionBook, Draft as FunctionDraft, Library as FunctionLibrary};

#[tauri::command]
pub async fn function_book(core: State<'_, CoreHandle>, library: Option<FunctionLibrary>, draft: Option<FunctionDraft>) -> Result<FunctionBook, String> {
    core.call_r(move |c| c.function_book(library, draft)).await
}

#[tauri::command]
pub async fn function_library(library: FunctionLibrary) -> Result<FunctionLibrary, String> {
    kxcore::functions::save_library(library)
}

#[tauri::command]
pub async fn function_save(core: State<'_, CoreHandle>, draft: FunctionDraft) -> Result<CommandOut, String> {
    core.call(move |c| c.function_save(draft)).await
}

#[tauri::command]
pub async fn function_register(core: State<'_, CoreHandle>, revision: String) -> Result<CommandOut, String> {
    core.call(move |c| c.register_description(revision)).await
}

#[tauri::command]
pub async fn function_export(core: State<'_, CoreHandle>, path: PathBuf) -> Result<(), String> {
    core.call_r(move |c| c.export_description(&path)).await
}

#[tauri::command]
pub async fn function_markers(core: State<'_, CoreHandle>) -> Result<std::collections::BTreeMap<i64, Vec<kxcore::functions::Marker>>, String> {
    core.call_r(move |c| c.function_markers()).await
}

#[tauri::command]
pub async fn function_target(core: State<'_, CoreHandle>, plant: ObjectId, tag: String) -> Result<(i64, u64), String> {
    core.call_r(move |c| c.function_target(plant, tag)).await
}

use kxproject::commissioning::Protocol;
#[tauri::command]
pub async fn ga_plants(core: State<'_, CoreHandle>) -> Result<Vec<(u32, String)>, String> {
    core.call_r(move |c| c.ga_plants()).await
}
#[tauri::command]
pub async fn ga_board(core: State<'_, CoreHandle>, id: kxproject::Id<kxproject::Plant>) -> Result<kxdocs::ga::Board, String> {
    core.call_r(move |c| c.ga_board(id)).await
}
#[tauri::command]
pub async fn ga_export(core: State<'_, CoreHandle>, id: kxproject::Id<kxproject::Plant>, kind: String, path: PathBuf) -> Result<(), String> {
    core.call_r(move |c| c.ga_export(id, &kind, &path)).await
}
#[tauri::command]
pub async fn ga_save(core: State<'_, CoreHandle>, previous: Protocol, returned: Protocol) -> Result<CommandOut, String> {
    core.call(move |c| c.ga_save(previous, returned)).await
}
#[tauri::command]
pub fn ga_return(previous: Protocol, text: String) -> Result<Protocol, String> {
    let returned: Protocol = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    previous.reconcile(returned.clone())?;
    Ok(returned)
}

#[tauri::command]
pub async fn planning(core: State<'_, CoreHandle>, input: serde_json::Value, token: Option<String>) -> Result<serde_json::Value, String> {
    core.call_r(move |c| c.planning(input, token)).await
}
