//! kloxy.ai Desktop (Tauri). Dünne Hülle: übersetzt Befehle der Oberfläche in Aufträge an den Kern-Thread.
//!
//! Aufruf: `kloxy [Schema.ewf] [--bench Ergebnis.json] [--top] [--page N]`

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_cmds;
mod app_cmds;
mod bench;
mod cmds_agents;
mod cmds_cabinet;
mod cmds_catalog;
mod cmds_chat;
mod cmds_check;
mod cmds_edit;
mod cmds_plant;
mod cmds_plc;
mod cmds_project;
mod cmds_settings;
mod cmds_structure;
mod cmds_symbols;
mod kern;
mod startup;
mod voice_rec;

fn main() {
    let cli = startup::Cli::parse();
    let is_bench = cli.is_bench();
    if !is_bench {
        startup::take_over_webview_data();
    }
    startup::init_settings(is_bench);
    let (bench, start, dev) = startup::states(&cli);
    let (core, cell) = startup::spawn_core(cli.project);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(core)
        .manage(bench)
        .manage(start)
        .manage(dev)
        // gelöste Fenster (`panel-…`) melden ihr Ende ans Hauptfenster; schliesst das Hauptfenster, endet das Programm
        .on_window_event(startup::window_event)
        .setup(move |app| {
            let _ = cell.set(app.handle().clone());
            startup::main_window(app)?;
            if is_bench {
                startup::keep_on_top(app);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // cmds_settings: Einstellungen, Kontextmenü, Umbenennen, Ordner
            cmds_settings::settings_get,
            cmds_settings::pin_overlay,
            cmds_settings::settings_resolved,
            cmds_settings::settings_set,
            cmds_settings::context_items,
            cmds_settings::typical_list,
            cmds_settings::rename_info,
            cmds_settings::rename_preview,
            cmds_settings::folders_tree,
            // cmds_check: Prüfungen, Norm, Simulation, Revisionsvergleich, Ausgabe
            cmds_check::designation_check,
            cmds_check::chan_check,
            cmds_check::chan_fix,
            cmds_check::pipe_check,
            cmds_check::device_check,
            cmds_check::loose_marks,
            cmds_check::std_info,
            cmds_check::std_run,
            cmds_check::std_fix,
            cmds_check::std_get,
            cmds_check::std_save,
            cmds_check::std_learn,
            cmds_check::sim_set,
            cmds_check::sim_view,
            cmds_check::sim_reset,
            cmds_check::sim_pointer,
            cmds_check::sim_operate,
            cmds_check::sim_devices,
            cmds_check::sim_timers,
            cmds_check::sim_timer_elapsed,
            cmds_check::sim_area,
            cmds_check::rev_marks,
            cmds_check::rev_compare,
            cmds_check::rev_old_page,
            cmds_check::rev_open_ask,
            cmds_check::rev_pdf_name,
            cmds_check::export_rev_pdf,
            cmds_check::export_svg,
            // cmds_cabinet: Schrank, Artikel, Geräte, Auswertungen, Makros
            cmds_cabinet::cabinet_overview,
            cmds_cabinet::cabinet_housings,
            cmds_cabinet::cabinet_add,
            cmds_cabinet::cabinet_update,
            cmds_cabinet::cabinet_move,
            cmds_cabinet::cabinet_plan_move,
            cmds_cabinet::cabinet_geometry,
            cmds_cabinet::cabinet_hit,
            cmds_cabinet::cabinet_target,
            cmds_cabinet::article_table,
            cmds_cabinet::article_set,
            cmds_cabinet::article_add,
            cmds_cabinet::article_export,
            cmds_cabinet::article_take_project,
            cmds_cabinet::article_delete_check,
            cmds_cabinet::article_delete,
            cmds_cabinet::device_detail,
            cmds_cabinet::type_candidates,
            cmds_cabinet::device_set_type,
            cmds_cabinet::article_products,
            cmds_cabinet::article_plan,
            cmds_cabinet::device_assign_article,
            cmds_cabinet::aux_candidates,
            cmds_cabinet::device_assign_master,
            cmds_cabinet::macro_list,
            cmds_cabinet::macro_delete,
            // cmds_structure: Anlagenstruktur, Blattdaten, Zuletzt, Inspektor
            cmds_structure::structure_info,
            cmds_structure::plant_new,
            cmds_structure::plant_change,
            cmds_structure::levels,
            cmds_structure::levels_set,
            cmds_structure::page_props,
            cmds_structure::page_props_set,
            cmds_structure::sheet_kind_set,
            cmds_structure::page_template_save,
            cmds_structure::recent_list,
            cmds_structure::recent_remove,
            cmds_structure::inspect_full,
            cmds_structure::device_tree,
            cmds_structure::page_objects,
            // cmds_symbols: Symbol-Explorer
            cmds_symbols::symbols_tree,
            cmds_symbols::symbols_lists,
            cmds_symbols::symbols_fav,
            cmds_symbols::symbols_roles,
            cmds_symbols::symbols_find,
            cmds_symbols::symbols_place_get,
            cmds_symbols::symbols_place_set,
            cmds_symbols::symbols_libraries,
            cmds_symbols::symbols_libraries_set,
            cmds_symbols::symbols_library_add,
            cmds_symbols::symbols_library_remove,
            cmds_symbols::symbols_articles,
            // cmds_chat: Chat-Anhänge, Sprache
            cmds_chat::chat_attach_paths,
            cmds_chat::chat_attach_bytes,
            cmds_chat::chat_detach,
            cmds_chat::chat_options,
            cmds_chat::chat_set,
            cmds_chat::chat_open_url,
            cmds_chat::voice_info,
            cmds_chat::voice_set,
            cmds_chat::voice_start,
            cmds_chat::voice_status,
            cmds_chat::voice_stop,
            cmds_chat::voice_cancel,
            cmds_chat::voice_plan,
            cmds_chat::voice_wav,
            cmds_chat::voice_realtime,
            cmds_chat::ai_dispatch_call,
            cmds_chat::ai_dispatch_log,
            cmds_chat::ai_dispatch_session,
            cmds_chat::ai_voice_live,
            // cmds_edit: Suchen, Umbenennen, Sprung, Zwischenablage
            cmds_edit::search_find,
            cmds_edit::rename_target,
            cmds_edit::edit_goto,
            cmds_edit::clip_info,
            cmds_edit::open_url,
            // cmds_catalog: Katalog und Symbole
            cmds_catalog::cat_list,
            cmds_catalog::cat_product_save,
            cmds_catalog::cat_status,
            cmds_catalog::cat_delete,
            cmds_catalog::cat_import_preview,
            cmds_catalog::cat_import_apply,
            cmds_catalog::cat_export,
            cmds_catalog::sym_overview,
            cmds_catalog::sym_save,
            cmds_catalog::sym_edit,
            cmds_catalog::sym_draw,
            cmds_catalog::sym_delete,
            cmds_catalog::sym_copy,
            cmds_catalog::sym_devices,
            cmds_catalog::sym_role_offers,
            cmds_catalog::sym_use_for_roles,
            cmds_catalog::sym_export,
            cmds_catalog::sym_import_preview,
            cmds_catalog::sym_import_apply,
            cmds_catalog::sym_import_drawing,
            cmds_catalog::sym_template,
            cmds_catalog::sym_uses,
            cmds_catalog::devtype_list,
            cmds_catalog::devtype_load,
            cmds_catalog::devtype_new,
            cmds_catalog::devtype_from_article,
            cmds_catalog::devtype_view,
            cmds_catalog::devtype_add_part,
            cmds_catalog::devtype_save,
            // cmds_agents: Agenten
            cmds_agents::agents_overview,
            cmds_agents::agent_create,
            cmds_agents::agent_update,
            cmds_agents::agent_duplicate,
            cmds_agents::agent_delete,
            cmds_agents::agent_move,
            cmds_agents::agents_restore_standard,
            // cmds_plant: E/A, Prinzipschema
            cmds_plant::io_overview,
            cmds_plc::plc_overview,
            cmds_plc::plc_catalog,
            cmds_plc::plc_module,
            cmds_plc::templates_tree,
            cmds_plant::pr_catalog,
            cmds_plant::pr_choices,
            cmds_plant::pr_defaults,
            cmds_plant::pr_findings,
            cmds_plant::pr_media,
            cmds_plant::pr_datapoint_info,
            // cmds_project: Projektdaten, Firma, Übersetzung, Revisionen, Listen
            cmds_project::project_data,
            cmds_project::project_data_set,
            cmds_project::project_state,
            cmds_project::project_create,
            cmds_project::project_add_to,
            cmds_project::project_resolve,
            cmds_project::address_book,
            cmds_project::address_book_set,
            cmds_project::address_book_remove,
            cmds_project::address_book_import,
            cmds_project::project_parties,
            cmds_project::project_party_add,
            cmds_project::project_party_remove,
            cmds_project::project_structure,
            cmds_project::project_space_set,
            cmds_project::project_space_remove,
            cmds_project::project_import_ifc,
            cmds_project::project_locations_from,
            cmds_project::project_plant_set,
            cmds_project::project_plant_remove,
            cmds_project::company_info,
            cmds_project::company_save,
            cmds_project::company_set_logo,
            cmds_project::company_apply,
            cmds_project::company_set_dir,
            cmds_project::translation_tables,
            cmds_project::translate_run,
            cmds_project::project_settings,
            cmds_project::project_settings_set,
            cmds_project::versions,
            cmds_project::ver_save,
            cmds_project::ver_restore,
            cmds_project::revisions,
            cmds_project::rev_entries,
            cmds_project::rev_start,
            cmds_project::rev_new,
            cmds_project::rev_reopen,
            cmds_project::rev_recover,
            cmds_project::rev_advance,
            cmds_project::rev_refresh,
            cmds_project::rev_release,
            cmds_project::rev_write_fields,
            cmds_project::rev_add_manual,
            cmds_project::rev_edit,
            cmds_project::rev_settings_set,
            cmds_project::list_kinds,
            cmds_project::list_overview,
            cmds_project::list_rebuild,
            cmds_project::list_templates,
            cmds_project::list_add_sheet,
            cmds_project::list_export_csv,
            cmds_project::list_write,
            cmds_project::list_table,
            cmds_project::list_set,
            cmds_project::list_set_cells,
            cmds_project::list_ai_syms,
            cmds_project::list_library,
            cmds_project::list_preview,
            cmds_project::list_def_save,
            cmds_project::list_def_remove,
            cmds_project::list_fill,
            cmds_project::list_export_xlsx,
            cmds_project::list_terminal_order,
            cmds_project::list_terminals_sorted,
            // app_cmds: Arbeitsbereich, Blätter, Ausgabe, Symbole, Eingaben
            app_cmds::workspace,
            app_cmds::locked_frames,
            app_cmds::choices,
            app_cmds::set_page,
            app_cmds::nav_rows,
            app_cmds::page_defaults,
            app_cmds::page_new,
            app_cmds::page_move,
            app_cmds::page_remove,
            app_cmds::pages_remove,
            app_cmds::page_insert,
            app_cmds::pages_of,
            app_cmds::new_project,
            app_cmds::output_name,
            app_cmds::export_pdf,
            app_cmds::export_dxf,
            app_cmds::print_pdf,
            app_cmds::io_rows,
            app_cmds::io_export,
            app_cmds::problems,
            app_cmds::field_devices,
            app_cmds::exec,
            app_cmds::exec_arg,
            app_cmds::symbols,
            app_cmds::symbol,
            app_cmds::inspect,
            app_cmds::open_project,
            app_cmds::to_kloxy,
            app_cmds::implemented,
            app_cmds::page,
            app_cmds::input,
            app_cmds::take_follow,
            // ai_cmds: KI
            ai_cmds::ai_providers,
            ai_cmds::ai_set_key,
            ai_cmds::ai_provider_add,
            ai_cmds::ai_provider_remove,
            ai_cmds::ai_provider_default,
            ai_cmds::ai_provider_update,
            ai_cmds::ai_provider_test,
            ai_cmds::ai_remove_key,
            ai_cmds::ai_tool_dev,
            ai_cmds::ai_snapshot,
            ai_cmds::ai_session,
            ai_cmds::ai_new_task,
            ai_cmds::ai_open_task,
            ai_cmds::ai_task_rename,
            ai_cmds::ai_task_pin,
            ai_cmds::ai_task_delete,
            ai_cmds::ai_set_mode,
            ai_cmds::ai_set_limit,
            ai_cmds::ai_set_clock,
            ai_cmds::ai_notify,
            ai_cmds::ai_queue_remove,
            ai_cmds::ai_answer,
            ai_cmds::ai_send,
            ai_cmds::ai_stop,
            ai_cmds::ai_reset,
            ai_cmds::ai_decide,
            // bench: Prüfstand
            bench::bench_target,
            bench::bench_mode,
            bench::bench_save,
            bench::bench_log,
            bench::bench_done,
            // startup: Start
            startup::start_page,
        ])
        .run(tauri::generate_context!())
        .expect("kloxy.ai konnte nicht starten");
}
