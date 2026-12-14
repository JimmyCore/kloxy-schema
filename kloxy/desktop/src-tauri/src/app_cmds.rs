//! General UI commands: workspace, command execution, page management, output, symbols, input.

use crate::kern::CoreHandle;
use kxcore::symbols::SymHit;
use kxcore::{CommandOut, InputEv, Inspect, WorkspaceInfo};
use tauri::ipc::Response;
use tauri::State;

#[tauri::command]
pub async fn workspace(core: State<'_, CoreHandle>) -> Result<WorkspaceInfo, String> {
    core.call(|c| c.info()).await
}

/// Runs a command from the registry (ribbon, command line, keys).
#[tauri::command]
pub async fn exec(core: State<'_, CoreHandle>, id: String) -> Result<CommandOut, String> {
    core.call(move |c| kxcore::exec(c, &id)).await
}

/// Command with an argument (`tool.place` with a symbol id, `dev.tag` with a tag).
#[tauri::command]
pub async fn exec_arg(core: State<'_, CoreHandle>, id: String, arg: String) -> Result<CommandOut, String> {
    core.call(move |c| kxcore::exec_arg(c, &id, Some(&arg))).await
}

/// Frames of the objects the user locked on a page (for marking them in the picture).
#[tauri::command]
pub async fn locked_frames(core: State<'_, CoreHandle>, num: i64) -> Result<Vec<[f64; 4]>, String> {
    core.call(move |c| c.doc.locked_frames(num)).await
}

#[derive(serde::Serialize)]
pub struct Choice {
    pub arg: String,
    pub label: String,
    pub hint: String,
}

/// Choice lists for insert and swap: `kit` (kits), `net` (rail sets and own nets),
/// `macro` (company macros), `swap` (symbols to swap, with search text), `twin` (sheets changed in MacSchema and in kloxy).
#[tauri::command]
pub async fn choices(core: State<'_, CoreHandle>, kind: String, query: Option<String>) -> Result<Vec<Choice>, String> {
    use kxcore::insert;
    let stem = |p: &std::path::Path| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    Ok(match kind.as_str() {
        "kit" => insert::kits().into_iter().map(|(n, t)| Choice { arg: n.to_string(), label: n.to_string(), hint: t.to_string() }).collect(),
        "net" => {
            let mut v: Vec<Choice> = insert::rail_sets().into_iter().map(|(n, rails)| Choice { arg: n.to_string(), label: n.to_string(), hint: rails.join(" · ") }).collect();
            v.extend(insert::ewd_files(&insert::net_dir()).iter().map(|p| Choice { arg: format!("own:{}", stem(p)), label: stem(p), hint: "eigenes Netz".into() }));
            v
        }
        "macro" => insert::ewd_files(&insert::macro_dir()).iter().map(|p| Choice { arg: stem(p), label: stem(p), hint: "Makro".into() }).collect(),
        "strip" => {
            core.call(|c| c.doc.session.as_ref().map(|s| s.strips("Kle_X")).unwrap_or_default()).await?.into_iter().map(|(_, t)| Choice { arg: t.clone(), label: t, hint: String::new() }).collect()
        }
        "termstrip" => {
            let q = query.unwrap_or_default();
            core.call(move |c| c.terminal_strip_choices(&q)).await?.into_iter().map(|(arg, label, hint)| Choice { arg, label, hint }).collect()
        }
        "twin" => core.call(|c| c.twin_conflict_choices()).await?.into_iter().map(|(arg, label, hint)| Choice { arg, label, hint }).collect(),
        "cable" => {
            core.call(|c| c.doc.session.as_ref().map(|s| s.strips("Kab_W")).unwrap_or_default()).await?.into_iter().map(|(_, t)| Choice { arg: t.clone(), label: t, hint: String::new() }).collect()
        }
        "swap" => {
            let q = query.unwrap_or_default();
            core.call(move |c| insert::swap_candidates(c, &q, false, 60)).await?.into_iter().map(|s| Choice { arg: s.id, label: s.name, hint: format!("{} · {}", s.group, s.kind) }).collect()
        }
        _ => vec![],
    })
}

/// The shown page: commands without a selection act on it.
#[tauri::command]
pub async fn set_page(core: State<'_, CoreHandle>, num: i64) -> Result<(), String> {
    core.call(move |c| c.set_view_page(num)).await?;
    Ok(())
}

/// Navigator rows (devices and units with state open/placed/different).
#[tauri::command]
pub async fn nav_rows(core: State<'_, CoreHandle>) -> Result<Vec<kxplant::lists::NavInfo>, String> {
    core.call(|c| c.doc.nav_rows()).await
}

/// Findings of the check (connections and reconciliation model ↔ schematic).
#[tauri::command]
pub async fn problems(core: State<'_, CoreHandle>) -> Result<Vec<kxplant::lists::Problem>, String> {
    core.call(|c| c.doc.problems()).await
}

/// I/O list (data points per channel of the controller).
#[tauri::command]
pub async fn io_rows(core: State<'_, CoreHandle>) -> Result<Vec<kxplant::lists::IoRow>, String> {
    core.call(|c| c.doc.io_rows()).await
}

/// Saves the I/O list as CSV; returns the number of rows.
#[tauri::command]
pub async fn io_export(core: State<'_, CoreHandle>, path: String) -> Result<usize, String> {
    core.call_r(move |c| c.doc.io_export(std::path::Path::new(&path))).await
}

/// File name proposal for PDF/DXF (page = 0: all pages).
#[tauri::command]
pub async fn output_name(core: State<'_, CoreHandle>, page: i64, ext: String) -> Result<String, String> {
    core.call(move |c| c.doc.default_output_name(if page > 0 { Some(page) } else { None }, &ext)).await
}

/// Writes the PDF (page = 0: all pages); returns the number of pages.
#[tauri::command]
pub async fn export_pdf(core: State<'_, CoreHandle>, path: String, page: i64, reason: Option<String>) -> Result<usize, String> {
    core.call_r(move |c| c.export_pdf_with(std::path::Path::new(&path), if page > 0 { Some(page) } else { None }, reason.as_deref())).await
}

/// Writes the page as DXF.
#[tauri::command]
pub async fn export_dxf(core: State<'_, CoreHandle>, path: String, page: i64) -> Result<(), String> {
    core.call_r(move |c| c.export_dxf(std::path::Path::new(&path), page)).await
}

/// Print: open the PDF in the default app (page = 0: all pages).
#[tauri::command]
pub async fn print_pdf(core: State<'_, CoreHandle>, page: i64, reason: Option<String>) -> Result<String, String> {
    core.call_r(move |c| c.doc.print_pdf(if page > 0 { Some(page) } else { None }, reason.as_deref()).map(|p| p.display().to_string())).await
}

// ---------------------------------------------------------------- Page management

/// Forms and page templates, next free number.
#[tauri::command]
pub async fn page_defaults(core: State<'_, CoreHandle>) -> Result<(Vec<kxplant::structure::FormInfo>, i64), String> {
    core.call(|c| (kxcore::pages::forms(), c.doc.next_page_num())).await
}

#[tauri::command]
pub async fn form_state(core: State<'_, CoreHandle>) -> Result<kxcore::formedit::FormState, String> {
    core.call(|c| c.form_state()).await
}

#[tauri::command]
pub async fn form_fields() -> Result<Vec<kxcore::formedit::FieldChoice>, String> {
    Ok(kxcore::formedit::form_fields())
}

#[tauri::command]
pub async fn form_new(core: State<'_, CoreHandle>, preset: kxsdk::standard::forms::Preset) -> Result<String, String> {
    core.call_r(move |c| c.form_new(preset, None).map(|p| p.to_string_lossy().into_owned())).await
}

#[tauri::command]
pub async fn form_add_field(core: State<'_, CoreHandle>, code: String, size: f64) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.form_add_field(&code, size)).await
}

#[tauri::command]
pub async fn form_set_paths(core: State<'_, CoreHandle>, first: i64, count: i64) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.form_set_paths(first, count)).await
}

#[tauri::command]
pub async fn form_import_frame(core: State<'_, CoreHandle>, file: String) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.form_import_frame(std::path::Path::new(&file))).await
}

#[tauri::command]
pub async fn form_set_list_areas(core: State<'_, CoreHandle>, areas: Vec<kxsdk::standard::forms::AreaFor>) -> Result<String, String> {
    core.call_r(move |c| c.form_set_list_areas(areas)).await
}

#[tauri::command]
pub async fn page_form_preview(core: State<'_, CoreHandle>, pages: Vec<i64>, form: String) -> Result<kxcore::pages::FormPreview, String> {
    core.call_r(move |c| c.page_form_preview(&pages, &form)).await
}

#[tauri::command]
pub async fn page_set_form(core: State<'_, CoreHandle>, pages: Vec<i64>, form: String) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.page_set_form(&pages, &form)).await
}

#[tauri::command]
pub async fn page_new(core: State<'_, CoreHandle>, num: i64, title: String, form: String) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.page_new(num, &title, &form)).await
}

#[tauri::command]
pub async fn page_move(core: State<'_, CoreHandle>, from: i64, to: i64) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.page_move(from, to)).await
}

#[tauri::command]
pub async fn page_remove(core: State<'_, CoreHandle>, num: i64) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.page_remove(num)).await
}

#[tauri::command]
pub async fn pages_remove(core: State<'_, CoreHandle>, nums: Vec<i64>) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.pages_remove(&nums)).await
}

/// Adds a sheet from a sheet template (`.kxt`, or an old `.ewd` page of the company).
#[tauri::command]
pub async fn page_from_template(core: State<'_, CoreHandle>, num: i64, path: String, title: String) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.page_from_template(num, std::path::Path::new(&path), &title)).await
}

#[tauri::command]
pub async fn page_insert(core: State<'_, CoreHandle>, num: i64, src: String, src_num: i64, title: String) -> Result<kxcore::pages::PageOut, String> {
    core.call_r(move |c| c.page_insert(num, &src, src_num, &title)).await
}

/// Pages of another schematic (for inserting).
#[tauri::command]
pub async fn pages_of(path: String) -> Result<Vec<(i64, String)>, String> {
    kxcore::pages::pages_of(std::path::Path::new(&path))
}

/// Creates and opens a new project. With unsaved changes it does not switch.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn new_project(
    core: State<'_, CoreHandle>,
    name: String,
    folder: String,
    template: String,
    form: String,
    title: String,
    discard: Option<bool>,
    format: Option<String>,
) -> Result<WorkspaceInfo, String> {
    let format = match format.as_deref() {
        None | Some("") => kxcore::pages::ProjectFormat::Ewf,
        Some(f) => kxcore::pages::ProjectFormat::parse(f).ok_or_else(|| format!("Das Format „{f}“ gibt es nicht (ewf oder kloxy)."))?,
    };
    core.call_r(move |c| {
        // an open AI proposal or a running AI request belongs to the old schematic: do not switch even with "verwerfen"
        if let Some(why) = c.switch_blocker() {
            return Err(why);
        }
        if c.info().dirty && discard != Some(true) {
            return Err("Es gibt Ungespeichertes: erst speichern (Strg+S).".to_string());
        }
        let target = kxcore::pages::new_project_as(&name, std::path::Path::new(&folder), std::path::Path::new(&template), std::path::Path::new(&form), &title, format)?;
        let new = kxcore::Workspace::open(&target);
        let info = new.info();
        match &info.error {
            Some(e) => Err(e.clone()),
            None => {
                // clipboard and AI state move along
                c.replace_with(new);
                Ok(info)
            }
        }
    })
    .await
}

/// Field devices the field branch can place.
#[tauri::command]
pub async fn field_devices(core: State<'_, CoreHandle>) -> Result<Vec<kxplant::lists::FieldDevice>, String> {
    core.call(|c| c.doc.field_devices()).await
}

/// Searches symbols (the page kind decides which kind comes first); without search text the everyday symbols.
#[tauri::command]
pub async fn symbols(core: State<'_, CoreHandle>, query: String, page: i64) -> Result<Vec<SymHit>, String> {
    core.call(move |c| {
        let principle = c.doc.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false);
        if query.trim().is_empty() {
            c.doc.book.quick(principle)
        } else {
            c.doc.book.search(&query, principle, 40)
        }
    })
    .await
}

/// Draw list of a symbol around the insertion point (preview, ghost).
#[tauri::command]
pub async fn symbol(core: State<'_, CoreHandle>, id: String, rot: Option<u8>, mirror: Option<bool>) -> Result<Response, String> {
    // rotated and mirrored for the ghost of the symbol tool (quarters 0 to 3)
    let (rot, mirror) = (rot.unwrap_or(0) % 4, mirror.unwrap_or(false));
    match core.call(move |c| if rot == 0 && !mirror { c.doc.symbol_bytes(&id) } else { c.doc.symbol_bytes_rot(&id, rot, mirror) }).await? {
        Some(mut b) => {
            b.extend_from_slice(&0u64.to_le_bytes());
            Ok(Response::new(b))
        }
        None => Err("Symbol nicht gefunden".into()),
    }
}

/// Properties of the selection for the head of the right column.
#[tauri::command]
pub async fn inspect(core: State<'_, CoreHandle>) -> Result<Inspect, String> {
    core.call(|c| kxcore::inspect(c)).await
}

/// Opens another schematic (folder `.ewf`). With unsaved changes it does not open.
#[tauri::command]
pub async fn open_project(core: State<'_, CoreHandle>, path: String, discard: Option<bool>) -> Result<WorkspaceInfo, String> {
    core.call_r(move |c| {
        // an open AI proposal or a running AI request belongs to the old schematic: do not switch even with "verwerfen"
        if let Some(why) = c.switch_blocker() {
            return Err(why);
        }
        if c.info().dirty && discard != Some(true) {
            return Err("Es gibt Ungespeichertes: erst speichern (Strg+S).".to_string());
        }
        // open first, then replace: if opening fails the old schema stays
        let mut new = kxcore::Workspace::open(std::path::Path::new(&path));
        // PLC symbols of the company library up to the app's state (the symbol list shows them right away)
        // and the PLC data up to the drawing (unsaved drawing, deleted or new symbols)
        kxcore::plc::on_open(&mut new);
        let info = new.info();
        match &info.error {
            Some(e) => Err(e.clone()),
            None => {
                // clipboard and AI state move along
                c.replace_with(new);
                Ok(info)
            }
        }
    })
    .await
}

/// The new kloxy schematic of [`to_kloxy`] and the report of the conversion.
#[derive(serde::Serialize)]
pub struct Converted {
    path: String,
    message: String,
}

/// Converts the open EWF project into a kloxy schematic next to it; the app then opens it like any other schematic.
#[tauri::command]
pub async fn to_kloxy(core: State<'_, CoreHandle>) -> Result<Converted, String> {
    core.call_r(|c| {
        // the app switches to the result: not while an AI proposal or request belongs to this schematic
        if let Some(why) = c.switch_blocker() {
            return Err(why);
        }
        let (path, message) = kxcore::kloxy::convert(c)?;
        Ok(Converted { path: path.to_string_lossy().into_owned(), message })
    })
    .await
}

/// Ids of the commands the core can run.
#[tauri::command]
pub fn implemented() -> Vec<&'static str> {
    kxcore::commands::implemented()
}

/// Draw list of a page as ArrayBuffer; the last 8 bytes are the computing time (µs, u64). It is computed
/// outside the core thread on a read copy, the draw list then goes into its
/// cache.
#[tauri::command]
pub async fn page(core: State<'_, CoreHandle>, num: i64) -> Result<Response, String> {
    let job = core.call(move |c| c.doc.page_job(num)).await?;
    let mut out = tauri::async_runtime::spawn_blocking(move || job.run()).await.map_err(|e| e.to_string())?;
    let mut bytes = std::mem::take(&mut out.bytes);
    bytes.extend_from_slice(&out.us.to_le_bytes());
    core.post(move |c| c.doc.take_page(&out));
    Ok(Response::new(bytes))
}

/// Result of the last follow-up (after the "follow" event).
#[tauri::command]
pub async fn take_follow(core: State<'_, CoreHandle>) -> Result<Option<kxcore::FollowOut>, String> {
    core.call(|c| c.doc.take_followed()).await
}

#[tauri::command]
/// Pointer input. `have`: number of the last answer the UI has; unchanged large fields come
/// empty then (`kxcore::draw::wire::InputWire`).
pub async fn input(core: State<'_, CoreHandle>, ev: InputEv, have: Option<u64>) -> Result<kxcore::wire::InputWire, String> {
    core.call(move |c| c.input_wire(ev, have.unwrap_or(0))).await
}
