//! Allgemeine Befehle der Oberfläche: Arbeitsbereich, Befehlsausführung, Blattverwaltung, Ausgabe, Symbole, Eingaben.

use crate::kern::CoreHandle;
use mscore::symbols::SymHit;
use mscore::{CommandOut, InputEv, Inspect, WorkspaceInfo};
use tauri::ipc::Response;
use tauri::State;

#[tauri::command]
pub async fn workspace(core: State<'_, CoreHandle>) -> Result<WorkspaceInfo, String> {
    core.call(|c| c.info()).await
}

/// Befehl aus dem Register ausführen (Menüband, Befehlszeile, Tasten).
#[tauri::command]
pub async fn exec(core: State<'_, CoreHandle>, id: String) -> Result<CommandOut, String> {
    core.call(move |c| mscore::exec(c, &id)).await
}

/// Befehl mit Argument (`tool.place` mit Symbol-Id, `dev.tag` mit Kennzeichen).
#[tauri::command]
pub async fn exec_arg(core: State<'_, CoreHandle>, id: String, arg: String) -> Result<CommandOut, String> {
    core.call(move |c| mscore::exec_arg(c, &id, Some(&arg))).await
}

/// Rahmen der vom Nutzer gesperrten Objekte eines Blatts (für die Kennzeichnung im Bild).
#[tauri::command]
pub async fn locked_frames(core: State<'_, CoreHandle>, num: i64) -> Result<Vec<[f64; 4]>, String> {
    core.call(move |c| c.locked_frames(num)).await
}

#[derive(serde::Serialize)]
pub struct Choice {
    pub arg: String,
    pub label: String,
    pub hint: String,
}

/// Auswahllisten für Einfügen und Tauschen: `kit` (Pakete), `net` (Schienensätze und eigene Netze),
/// `macro` (Makros der Firma), `swap` (Symbole zum Tauschen, mit Suchtext).
#[tauri::command]
pub async fn choices(core: State<'_, CoreHandle>, kind: String, query: Option<String>) -> Result<Vec<Choice>, String> {
    use mscore::insert;
    let stem = |p: &std::path::Path| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    Ok(match kind.as_str() {
        "kit" => insert::kits().into_iter().map(|(n, t)| Choice { arg: n.to_string(), label: n.to_string(), hint: t.to_string() }).collect(),
        "net" => {
            let mut v: Vec<Choice> = insert::rail_sets().into_iter().map(|(n, rails)| Choice { arg: n.to_string(), label: n.to_string(), hint: rails.join(" · ") }).collect();
            v.extend(insert::ewd_files(&insert::net_dir()).iter().map(|p| Choice { arg: format!("own:{}", stem(p)), label: stem(p), hint: "eigenes Netz".into() }));
            v
        }
        "macro" => insert::ewd_files(&insert::macro_dir()).iter().map(|p| Choice { arg: stem(p), label: stem(p), hint: "Makro".into() }).collect(),
        "strip" => core.call(|c| c.session.as_ref().map(|s| s.strips("Kle_X")).unwrap_or_default()).await?.into_iter().map(|(_, t)| Choice { arg: t.clone(), label: t, hint: String::new() }).collect(),
        "termstrip" => {
            let q = query.unwrap_or_default();
            core.call(move |c| c.terminal_strip_choices(&q)).await?.into_iter().map(|(arg, label, hint)| Choice { arg, label, hint }).collect()
        }
        "cable" => core.call(|c| c.session.as_ref().map(|s| s.strips("Kab_W")).unwrap_or_default()).await?.into_iter().map(|(_, t)| Choice { arg: t.clone(), label: t, hint: String::new() }).collect(),
        "swap" => {
            let q = query.unwrap_or_default();
            core.call(move |c| insert::swap_candidates(c, &q, false, 60)).await?.into_iter().map(|s| Choice { arg: s.id, label: s.name, hint: format!("{} · {}", s.group, s.kind) }).collect()
        }
        _ => vec![],
    })
}

/// Das gezeigte Blatt: Befehle ohne Auswahl wirken darauf.
#[tauri::command]
pub async fn set_page(core: State<'_, CoreHandle>, num: i64) -> Result<(), String> {
    core.call(move |c| c.set_view_page(num)).await?;
    Ok(())
}

/// Navigatorzeilen (Geräte und Aggregate mit Zustand offen/platziert/abweichend).
#[tauri::command]
pub async fn nav_rows(core: State<'_, CoreHandle>) -> Result<Vec<mscore::project::NavInfo>, String> {
    core.call(|c| c.nav_rows()).await
}

/// Befunde der Prüfung (Verbindungen und Abgleich Modell ↔ Schema).
#[tauri::command]
pub async fn problems(core: State<'_, CoreHandle>) -> Result<Vec<mscore::project::Problem>, String> {
    core.call(|c| c.problems()).await
}

/// E/A-Liste (Datenpunkte je Kanal des Steuergeräts).
#[tauri::command]
pub async fn io_rows(core: State<'_, CoreHandle>) -> Result<Vec<mscore::project::IoRow>, String> {
    core.call(|c| c.io_rows()).await
}

/// E/A-Liste als CSV speichern; liefert die Zahl der Zeilen.
#[tauri::command]
pub async fn io_export(core: State<'_, CoreHandle>, path: String) -> Result<usize, String> {
    core.call_r(move |c| c.io_export(std::path::Path::new(&path))).await
}

/// Dateiname-Vorschlag für PDF/DXF (page = 0: alle Blätter).
#[tauri::command]
pub async fn output_name(core: State<'_, CoreHandle>, page: i64, ext: String) -> Result<String, String> {
    core.call(move |c| c.default_output_name(if page > 0 { Some(page) } else { None }, &ext)).await
}

/// PDF schreiben (page = 0: alle Blätter); liefert die Zahl der Blätter.
#[tauri::command]
pub async fn export_pdf(core: State<'_, CoreHandle>, path: String, page: i64) -> Result<usize, String> {
    core.call_r(move |c| c.export_pdf(std::path::Path::new(&path), if page > 0 { Some(page) } else { None })).await
}

/// Blatt als DXF schreiben.
#[tauri::command]
pub async fn export_dxf(core: State<'_, CoreHandle>, path: String, page: i64) -> Result<(), String> {
    core.call_r(move |c| c.export_dxf(std::path::Path::new(&path), page)).await
}

/// Drucken: PDF im Standardprogramm öffnen (page = 0: alle Blätter).
#[tauri::command]
pub async fn print_pdf(core: State<'_, CoreHandle>, page: i64) -> Result<String, String> {
    core.call_r(move |c| c.print_pdf(if page > 0 { Some(page) } else { None }).map(|p| p.display().to_string())).await
}

// ---------------------------------------------------------------- Blattverwaltung

/// Formulare und Blattvorlagen, nächste freie Nummer.
#[tauri::command]
pub async fn page_defaults(core: State<'_, CoreHandle>) -> Result<(Vec<mscore::pages::FormInfo>, i64), String> {
    core.call(|c| (c.forms(), c.next_page_num())).await
}

#[tauri::command]
pub async fn page_new(core: State<'_, CoreHandle>, num: i64, title: String, form: String) -> Result<mscore::pages::PageOut, String> {
    core.call_r(move |c| c.page_new(num, &title, &form)).await
}

#[tauri::command]
pub async fn page_move(core: State<'_, CoreHandle>, from: i64, to: i64) -> Result<mscore::pages::PageOut, String> {
    core.call_r(move |c| c.page_move(from, to)).await
}

#[tauri::command]
pub async fn page_remove(core: State<'_, CoreHandle>, num: i64) -> Result<mscore::pages::PageOut, String> {
    core.call_r(move |c| c.page_remove(num)).await
}

#[tauri::command]
pub async fn pages_remove(core: State<'_, CoreHandle>, nums: Vec<i64>) -> Result<mscore::pages::PageOut, String> {
    core.call_r(move |c| c.pages_remove(&nums)).await
}

#[tauri::command]
pub async fn page_insert(core: State<'_, CoreHandle>, num: i64, src: String, src_num: i64, title: String) -> Result<mscore::pages::PageOut, String> {
    core.call_r(move |c| c.page_insert(num, &src, src_num, &title)).await
}

/// Blätter eines anderen Schemas (zum Einsetzen).
#[tauri::command]
pub async fn pages_of(path: String) -> Result<Vec<(i64, String)>, String> {
    mscore::Workspace::pages_of(std::path::Path::new(&path))
}

/// Neues Projekt anlegen und öffnen. Mit Ungespeichertem wird nicht gewechselt.
#[tauri::command]
pub async fn new_project(core: State<'_, CoreHandle>, name: String, folder: String, template: String, form: String, title: String, discard: Option<bool>) -> Result<WorkspaceInfo, String> {
    core.call_r(move |c| {
        // ein offener KI-Vorschlag oder eine laufende KI-Anfrage gehört zum alten Schema: auch mit „verwerfen“ nicht wechseln
        if let Some(why) = c.switch_blocker() {
            return Err(why);
        }
        if c.info().dirty && discard != Some(true) {
            return Err("Es gibt Ungespeichertes: erst speichern (Strg+S).".to_string());
        }
        let target = mscore::pages::new_project(&name, std::path::Path::new(&folder), std::path::Path::new(&template), std::path::Path::new(&form), &title)?;
        let new = mscore::Workspace::open(&target);
        let info = new.info();
        match &info.error {
            Some(e) => Err(e.clone()),
            None => {
                // Zwischenablage und KI-Stand ziehen mit
                c.replace_with(new);
                Ok(info)
            }
        }
    })
    .await
}

/// Feldgeräte, die der Feldabgang setzen kann.
#[tauri::command]
pub async fn field_devices(core: State<'_, CoreHandle>) -> Result<Vec<mscore::project::FieldDevice>, String> {
    core.call(|c| c.field_devices()).await
}

/// Symbole suchen (Blattart bestimmt, welche Art zuerst kommt); ohne Suchtext die Alltags-Symbole.
#[tauri::command]
pub async fn symbols(core: State<'_, CoreHandle>, query: String, page: i64) -> Result<Vec<SymHit>, String> {
    core.call(move |c| {
        let principle = c.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false);
        if query.trim().is_empty() {
            c.book.quick(principle)
        } else {
            c.book.search(&query, principle, 40)
        }
    })
    .await
}

/// Zeichenliste eines Symbols um den Einfügepunkt (Vorschau, Schattenbild).
#[tauri::command]
pub async fn symbol(core: State<'_, CoreHandle>, id: String, rot: Option<u8>, mirror: Option<bool>) -> Result<Response, String> {
    // gedreht und gespiegelt für das Schattenbild des Symbol-Werkzeugs (Viertel 0 bis 3)
    let (rot, mirror) = (rot.unwrap_or(0) % 4, mirror.unwrap_or(false));
    match core.call(move |c| if rot == 0 && !mirror { c.symbol_bytes(&id) } else { c.symbol_bytes_rot(&id, rot, mirror) }).await? {
        Some(mut b) => {
            b.extend_from_slice(&0u64.to_le_bytes());
            Ok(Response::new(b))
        }
        None => Err("Symbol nicht gefunden".into()),
    }
}

/// Eigenschaften der Auswahl für den Kopf der rechten Spalte.
#[tauri::command]
pub async fn inspect(core: State<'_, CoreHandle>) -> Result<Inspect, String> {
    core.call(|c| mscore::inspect(c)).await
}

/// Ein anderes Schema öffnen (Ordner `.ewf`). Mit Ungespeichertem wird nicht geöffnet.
#[tauri::command]
pub async fn open_project(core: State<'_, CoreHandle>, path: String, discard: Option<bool>) -> Result<WorkspaceInfo, String> {
    core.call_r(move |c| {
        // ein offener KI-Vorschlag oder eine laufende KI-Anfrage gehört zum alten Schema: auch mit „verwerfen“ nicht wechseln
        if let Some(why) = c.switch_blocker() {
            return Err(why);
        }
        if c.info().dirty && discard != Some(true) {
            return Err("Es gibt Ungespeichertes: erst speichern (Strg+S).".to_string());
        }
        // open first, then replace: if opening fails the old schema stays
        let mut new = mscore::Workspace::open(std::path::Path::new(&path));
        // SPS-Symbole der Firmenbibliothek auf dem Stand des Programms (die Symbolliste zeigt sie gleich richtig)
        // und die SPS-Daten auf den Stand der Zeichnung (nicht gespeicherte Zeichnung, gelöschte oder neue Symbole)
        mscore::plc::on_open(&mut new);
        let info = new.info();
        match &info.error {
            Some(e) => Err(e.clone()),
            None => {
                // Zwischenablage und KI-Stand ziehen mit
                c.replace_with(new);
                Ok(info)
            }
        }
    })
    .await
}

/// Ids der Befehle, die der Kern ausführen kann.
#[tauri::command]
pub fn implemented() -> Vec<&'static str> {
    mscore::commands::implemented()
}

/// Zeichenliste eines Blatts als ArrayBuffer; die letzten 8 Byte sind die Rechenzeit (µs, u64). Gerechnet wird
/// ausserhalb des Kern-Threads auf einer Lese-Kopie (Tempo-Plan P2), die Zeichenliste geht danach in seinen
/// Zwischenspeicher.
#[tauri::command]
pub async fn page(core: State<'_, CoreHandle>, num: i64) -> Result<Response, String> {
    let job = core.call(move |c| c.page_job(num)).await?;
    let mut out = tauri::async_runtime::spawn_blocking(move || job.run()).await.map_err(|e| e.to_string())?;
    let mut bytes = std::mem::take(&mut out.bytes);
    bytes.extend_from_slice(&out.us.to_le_bytes());
    core.post(move |c| c.take_page(&out));
    Ok(Response::new(bytes))
}

/// Ergebnis des letzten Nachlaufs (nach dem Ereignis „follow“).
#[tauri::command]
pub async fn take_follow(core: State<'_, CoreHandle>) -> Result<Option<mscore::FollowOut>, String> {
    core.call(|c| c.take_followed()).await
}

#[tauri::command]
/// Eingabe des Zeigers. `have`: Nummer der letzten Antwort, die die Oberfläche hat; unveränderte grosse Felder kommen
/// dann leer (`mscore::draw::wire::InputWire`, Tempo-Plan P5).
pub async fn input(core: State<'_, CoreHandle>, ev: InputEv, have: Option<u64>) -> Result<mscore::wire::InputWire, String> {
    core.call(move |c| c.input_wire(ev, have.unwrap_or(0))).await
}
