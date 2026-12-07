//! Tauri-Befehle der Fenster „Schaltschrank“, „Artikel“, „Auswertungen“ und „Makros“. Dünne Hülle um
//! `mscore::{cabinet, articles, evaluations, macros}`; die Fachlogik steht im Kern. Antworten, die das Schema ändern,
//! tragen `gen` und `flags` (wie `CommandOut`), damit die Oberfläche Blätter und Statusleiste nachführt.

use crate::kern::CoreHandle;
use mscore::articles::{self, ArtField, ArtOrigin, ArtPlan, ArtSources, ArticleItem, ArticleTable, DeleteOut, DeleteRow, DeviceDetail, MasterCand, ProductChoice, TypeCand};
use mscore::cabinet::{CabGeo, CabHit, CabTarget, CabinetOut, CabinetOverview, HousingInfo, MovePlan, MoveReq};
use mscore::evaluations::{EvalKind, PartsOverview};
use mscore::lists::{ListData, TableOut};
use mscore::macros::MacroInfo;
use mscore::{CommandOut, Flags, Workspace};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;

/// Antwort eines Befehls, der das Schema ändern kann, mit dem Stand nach der Änderung.
#[derive(Serialize)]
pub struct Out<T: Serialize> {
    #[serde(flatten)]
    val: T,
    gen: u64,
    flags: Flags,
}

fn stamp<T: Serialize>(w: &Workspace, val: T) -> Out<T> {
    Out { val, gen: w.gen, flags: w.flags() }
}

fn dir_of(dir: &Option<String>) -> Option<PathBuf> {
    dir.as_ref().filter(|d| !d.trim().is_empty()).map(PathBuf::from)
}

fn src_of(company: &Option<String>) -> ArtSources {
    ArtSources { company_dir: dir_of(company), ..Default::default() }
}

fn all_pages(w: &Workspace) -> Vec<i64> {
    w.session.as_ref().map(|s| s.page_list().into_iter().map(|p| p.0).collect()).unwrap_or_default()
}

/// Meldung und geänderte Blätter einer Änderung am Gerät (wie das Ergebnis eines Befehls).
fn device_out(w: &mut Workspace, r: Result<String, String>) -> Result<CommandOut, String> {
    let message = r?;
    let changed = all_pages(w);
    Ok(CommandOut { ok: true, message, gen: w.gen, changed, selection: w.sel_ids(), flags: Some(w.flags()), ghost: None, auto_links: None })
}

// ---------------------------------------------------------------- Schaltschrank

#[tauri::command]
pub async fn cabinet_overview(core: State<'_, CoreHandle>) -> Result<CabinetOverview, String> {
    core.call(|c| c.cabinet_overview()).await
}

#[tauri::command]
pub async fn cabinet_housings(core: State<'_, CoreHandle>) -> Result<Vec<HousingInfo>, String> {
    core.call(|c| c.cabinet_housings()).await
}

#[tauri::command]
pub async fn cabinet_add(core: State<'_, CoreHandle>, ort: String, housing: String, num: Option<i64>, title: Option<String>) -> Result<Out<CabinetOut>, String> {
    core.call_r(move |c| -> Result<Out<CabinetOut>, String> {
        let r = c.cabinet_add(&ort, &housing, num, title.as_deref())?;
        Ok(stamp(c, r))
    })
    .await
}

#[tauri::command]
pub async fn cabinet_update(core: State<'_, CoreHandle>, ort: Option<String>) -> Result<Out<CabinetOut>, String> {
    core.call_r(move |c| -> Result<Out<CabinetOut>, String> {
        let r = c.cabinet_update(ort.as_deref())?;
        Ok(stamp(c, r))
    })
    .await
}

#[tauri::command]
pub async fn cabinet_move(core: State<'_, CoreHandle>, req: MoveReq) -> Result<Out<CabinetOut>, String> {
    core.call_r(move |c| -> Result<Out<CabinetOut>, String> {
        let r = c.cabinet_move(&req)?;
        Ok(stamp(c, r))
    })
    .await
}

#[tauri::command]
pub async fn cabinet_plan_move(core: State<'_, CoreHandle>, req: MoveReq) -> Result<MovePlan, String> {
    core.call(move |c| c.cabinet_plan_move(&req)).await
}

#[tauri::command]
pub async fn cabinet_geometry(core: State<'_, CoreHandle>, page: i64) -> Result<Vec<CabGeo>, String> {
    core.call(move |c| c.cabinet_geometry(page)).await
}

#[tauri::command]
pub async fn cabinet_hit(core: State<'_, CoreHandle>, page: i64, x: f64, y: f64) -> Result<Option<CabHit>, String> {
    core.call(move |c| c.cabinet_hit(page, x, y)).await
}

#[tauri::command]
pub async fn cabinet_target(core: State<'_, CoreHandle>, page: i64, ort: String, master: kxmodel::PlacementId, x: f64, y: f64) -> Result<Option<CabTarget>, String> {
    core.call(move |c| c.cabinet_target(page, &ort, master, x, y)).await
}

// ---------------------------------------------------------------- Artikelstamm (Reiter „Artikel“)

#[tauri::command(async)]
pub fn article_table(dir: Option<String>) -> ArticleTable {
    articles::article_table(&src_of(&dir))
}

#[tauri::command(async)]
pub fn article_set(origin: ArtOrigin, id: String, version: u32, field: ArtField, value: String, dir: Option<String>) -> Result<ArticleItem, String> {
    articles::article_set(&src_of(&dir), origin, &id, version, field, &value)
}

#[tauri::command(async)]
pub fn article_add(maker: String, typ: String, dir: Option<String>) -> Result<ArticleItem, String> {
    articles::article_add(&src_of(&dir), &maker, &typ)
}

#[tauri::command(async)]
pub fn article_export(path: String, ids: Vec<String>, dir: Option<String>) -> Result<usize, String> {
    articles::article_export(&src_of(&dir), &ids, Path::new(&path))
}

#[tauri::command]
pub async fn article_take_project(core: State<'_, CoreHandle>, dir: Option<String>) -> Result<usize, String> {
    core.call_r(move |c| articles::article_take_project(c, &src_of(&dir))).await
}

/// Was Löschen mit den Artikeln täte (im offenen Projekt verwendet: abkündigen statt löschen).
#[tauri::command]
pub async fn article_delete_check(core: State<'_, CoreHandle>, ids: Vec<String>, dir: Option<String>) -> Result<Vec<DeleteRow>, String> {
    core.call_r(move |c| articles::article_delete_check(Some(&*c), &src_of(&dir), &ids)).await
}

/// Artikel des Katalogs löschen (im offenen Projekt verwendete werden abgekündigt).
#[tauri::command]
pub async fn article_delete(core: State<'_, CoreHandle>, ids: Vec<String>, dir: Option<String>) -> Result<DeleteOut, String> {
    core.call_r(move |c| articles::article_delete(Some(&*c), &src_of(&dir), &ids)).await
}

// ---------------------------------------------------------------- Gerät: Typ, Artikel, Hilfskontakt

#[tauri::command]
pub async fn device_detail(core: State<'_, CoreHandle>) -> Result<Option<DeviceDetail>, String> {
    core.call(|c| c.device_detail()).await
}

#[tauri::command]
pub async fn type_candidates(core: State<'_, CoreHandle>, query: String, only_group: Option<String>, limit: usize) -> Result<Vec<TypeCand>, String> {
    core.call(move |c| c.type_candidates(&query, only_group.as_deref(), limit, &ArtSources::default())).await
}

/// Auswahl noch die, die der Dialog beim Öffnen sah (Blatt + Objekt des Geräts)? Sonst nichts ändern.
fn still_selected(c: &mut mscore::Workspace, at: &Option<(i64, kxmodel::ElementId)>) -> Result<(), String> {
    match at {
        // dasselbe Gerät wie beim Öffnen des Dialogs (die Befehle wirken auf das erste Gerät der Auswahl)
        Some((page, obj)) if !c.device_detail().map(|d| d.page == *page && d.obj == *obj).unwrap_or(false) => Err("Die Auswahl hat sich geändert. Bitte das Gerät erneut wählen.".into()),
        _ => Ok(()),
    }
}

#[tauri::command]
pub async fn device_set_type(core: State<'_, CoreHandle>, typ: String, at: Option<(i64, kxmodel::ElementId)>) -> Result<CommandOut, String> {
    core.call_r(move |c| -> Result<CommandOut, String> {
        still_selected(c, &at)?;
        let r = c.device_set_type(&typ, &ArtSources::default());
        device_out(c, r)
    })
    .await
}

#[tauri::command]
pub async fn article_products(core: State<'_, CoreHandle>, query: String, limit: usize) -> Result<Vec<ProductChoice>, String> {
    core.call(move |c| c.article_products(&query, limit, &ArtSources::default())).await
}

#[tauri::command]
pub async fn article_plan(core: State<'_, CoreHandle>, product: String) -> Result<ArtPlan, String> {
    core.call_r(move |c| c.article_plan(&product, &ArtSources::default())).await
}

#[tauri::command]
pub async fn device_assign_article(core: State<'_, CoreHandle>, product: String, at: Option<(i64, kxmodel::ElementId)>) -> Result<CommandOut, String> {
    core.call_r(move |c| -> Result<CommandOut, String> {
        still_selected(c, &at)?;
        let r = c.device_assign_article(&product, &ArtSources::default());
        device_out(c, r)
    })
    .await
}

#[tauri::command]
pub async fn aux_candidates(core: State<'_, CoreHandle>) -> Result<Vec<MasterCand>, String> {
    core.call_r(|c| c.aux_candidates()).await
}

#[tauri::command]
pub async fn device_assign_master(core: State<'_, CoreHandle>, master: String, at: Option<(i64, kxmodel::ElementId)>) -> Result<CommandOut, String> {
    core.call_r(move |c| -> Result<CommandOut, String> {
        still_selected(c, &at)?;
        let r = c.device_assign_master(&master);
        device_out(c, r)
    })
    .await
}

// ---------------------------------------------------------------- Auswertungen

#[tauri::command]
pub fn eval_kinds() -> Vec<EvalKind> {
    mscore::evaluations::eval_kinds()
}

#[tauri::command]
pub async fn eval_data(core: State<'_, CoreHandle>, id: String) -> Result<ListData, String> {
    core.call_r(move |c| c.eval_data(&id, &ArtSources::default())).await
}

#[tauri::command]
pub async fn eval_export_csv(core: State<'_, CoreHandle>, id: String, path: String) -> Result<usize, String> {
    core.call_r(move |c| c.eval_export_csv(&id, Path::new(&path), &ArtSources::default())).await
}

#[tauri::command]
pub async fn parts_overview(core: State<'_, CoreHandle>) -> Result<PartsOverview, String> {
    core.call_r(|c| c.parts_overview(&ArtSources::default())).await
}

#[tauri::command]
pub async fn parts_write_sheet(core: State<'_, CoreHandle>) -> Result<Out<TableOut>, String> {
    core.call_r(|c| -> Result<Out<TableOut>, String> {
        let r = c.parts_write_sheet(&ArtSources::default())?;
        Ok(stamp(c, r))
    })
    .await
}

// ---------------------------------------------------------------- Makros und Netze

#[tauri::command(async)]
pub fn macro_list() -> Vec<MacroInfo> {
    mscore::macros::macro_list(None, None)
}

#[tauri::command(async)]
pub fn macro_delete(kind: String, name: String) -> Result<String, String> {
    mscore::macros::macro_delete(&kind, &name, None, None)
}
