//! Prüfstand (`--bench Ergebnis.json`): Messlauf der Oberfläche, Bilder und Protokoll neben der Messdatei.

use crate::kern::CoreHandle;
use std::path::PathBuf;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};

/// Ziel der Messdatei (`--bench`); ohne Wert ist kein Messlauf aktiv.
pub struct Bench(pub Option<PathBuf>);

/// Punkt auf einem Gerät mit Anschlüssen (nur für den Messlauf).
#[tauri::command]
pub async fn bench_target(core: State<'_, CoreHandle>, page: i64) -> Result<Option<[f64; 2]>, String> {
    core.call(move |c| {
        let items = c.doc.page_items(page);
        let m = c.doc.model(page)?;
        for d in m.devices.iter().filter(|d| !d.pins.is_empty()) {
            for it in items.iter() {
                if let (Some(o), kxmodel::draw::Prim::Path { pts, .. }) = (it.obj, &it.prim) {
                    if d.contains(o) && pts.len() >= 2 {
                        return Some(pts[0]);
                    }
                }
            }
        }
        None
    })
    .await
}

#[tauri::command]
pub fn bench_mode(bench: State<'_, Bench>) -> bool {
    bench.0.is_some()
}

/// Bild aus der Oberfläche speichern (Rohdaten im Rumpf, Dateiname im Kopf `x-name`), neben die Messdatei.
#[tauri::command]
pub fn bench_save(bench: State<'_, Bench>, request: Request<'_>) -> Result<(), String> {
    let Some(out) = &bench.0 else { return Err("kein Messlauf".into()) };
    let name = request.headers().get("x-name").and_then(|v| v.to_str().ok()).unwrap_or("bild.png").replace(['/', '\\'], "_");
    let InvokeBody::Raw(data) = request.body() else { return Err("Rohdaten erwartet".into()) };
    let dir = out.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    std::fs::write(dir.join(name), data).map_err(|e| e.to_string())
}

/// Protokollzeile des Messlaufs (neben die Messdatei, Endung `.log`).
#[tauri::command]
pub fn bench_log(bench: State<'_, Bench>, line: String) {
    if let Some(out) = &bench.0 {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(out.with_extension("log")) {
            let _ = writeln!(f, "{line}");
        }
    }
}

#[tauri::command]
pub fn bench_done(app: AppHandle, bench: State<'_, Bench>, report: String) -> Result<(), String> {
    if let Some(out) = &bench.0 {
        std::fs::write(out, report).map_err(|e| e.to_string())?;
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn bench_resources(core: State<'_, CoreHandle>, bench: State<'_, Bench>, phase: String, page: i64) -> Result<serde_json::Value, String> {
    let report = bench.0.as_ref().ok_or("Kein Messlauf.")?;
    crate::resources::run(&core, report, &phase, page).await
}
