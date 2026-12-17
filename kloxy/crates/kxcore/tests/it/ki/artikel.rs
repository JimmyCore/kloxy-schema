//! AI tools for the article master, without a model, on the sample project Mehrzweckhalle Nord (own project): take over
//! the project's types, search, change, create, delete (used ones are only marked discontinued), output, and in mode
//! "Fragen" only search. The company folder (and with it the catalog) is a temp folder; one file, one test, because the
//! company folder applies to the whole flow.

use kxagents::agents::Store;
use kxagents::flow::Mode;
use kxcore::Workspace;
use serde_json::{json, Value};
use std::path::Path;

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn find<'a>(v: &'a Value, typ: &str) -> Option<&'a Value> {
    v["articles"].as_array().unwrap().iter().find(|a| a["typ"] == typ)
}

#[test]
fn the_agent_keeps_the_article_master_take_search_edit_add_delete_and_export() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("kxcore-ai-articles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.kx.json"), dir.join("Mehrzweckhalle_Nord.kx.json")).unwrap();
    let firma = dir.join("Firma");
    std::fs::create_dir_all(&firma).unwrap();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dir.join("auftraege"));
    // every kind of work, signed in as someone who keeps the catalogue
    let _who = kxcore::users::SignedInHere::enter(kxcore::users::SignedIn::named("anna", "Anna Muster", &[kxcore::users::Role::Draw, kxcore::users::Role::Catalog]));
    let z = w.ai_new_task(7).unwrap();

    // the project's types as articles
    let (r, _) = w.ai_tool(z, "take_project_articles", &json!({})).unwrap();
    let added = r["added"].as_u64().unwrap();
    assert!(added > 0, "{r}");
    let (all, _) = w.ai_tool(z, "search_article_master", &json!({})).unwrap();
    assert!(all["found"].as_u64().unwrap() >= added, "{all}");
    let first = all["articles"][0].clone();
    let typ = first["typ"].as_str().unwrap().to_string();

    // search by words, change by type
    let (hit, _) = w.ai_tool(z, "search_article_master", &json!({ "query": typ })).unwrap();
    assert!(find(&hit, &typ).is_some(), "{hit}");
    let (r, line) = w.ai_tool(z, "edit_article", &json!({ "id": typ, "set": { "price": 42.5, "supplier": "Grosshandel", "article_no": "A-1" } })).unwrap();
    assert_eq!(r["article"]["price"], 42.5, "{r}");
    assert_eq!(r["article"]["supplier"], "Grosshandel");
    assert_eq!(r["article"]["article_no"], "A-1");
    assert!(!r["article"]["price_date"].as_str().unwrap().is_empty(), "Preisstand gesetzt");
    assert!(line.contains(&typ));
    assert!(w.ai_tool(z, "edit_article", &json!({ "id": typ, "set": { "farbe": "rot" } })).unwrap_err().contains("farbe"));
    assert!(w.ai_tool(z, "edit_article", &json!({ "id": "Gibt es nicht 99", "set": { "price": 1 } })).unwrap_err().contains("search_article_master"));

    // create and delete again; a type of the project is only marked discontinued
    let (r, _) = w.ai_tool(z, "add_article", &json!({ "maker": "Probe AG", "typ": "PX-1", "set": { "name": "Probeartikel", "group": "<Probe>" } })).unwrap();
    assert_eq!(r["article"]["name"], "Probeartikel", "{r}");
    let new_id = r["article"]["id"].as_str().unwrap().to_string();
    assert!(w.ai_tool(z, "add_article", &json!({ "maker": "Probe AG", "typ": "PX-1" })).unwrap_err().contains("gibt es schon"));
    let (r, _) = w.ai_tool(z, "delete_articles", &json!({ "ids": [new_id, typ] })).unwrap();
    assert_eq!(r["deleted"], json!(["Probe AG PX-1"]), "{r}");
    assert_eq!(r["deprecated"].as_array().unwrap().len(), 1, "{r}");
    let (after, _) = w.ai_tool(z, "search_article_master", &json!({ "query": "PX-1" })).unwrap();
    assert_eq!(after["found"], 0, "{after}");
    let (after, _) = w.ai_tool(z, "search_article_master", &json!({ "query": typ })).unwrap();
    assert_eq!(find(&after, &typ).unwrap()["status"], "abgekündigt", "{after}");

    // output, never overwrite
    let to = dir.join("aus").join("Artikel.xlsx");
    let (r, _) = w.ai_tool(z, "export_articles", &json!({ "to": to.display().to_string() })).unwrap();
    assert_eq!(r["articles"].as_u64().unwrap(), added, "{r}");
    assert!(to.is_file());
    assert!(w.ai_tool(z, "export_articles", &json!({ "to": to.display().to_string() })).unwrap_err().contains("gibt es schon"));
    assert!(w.ai_tool(z, "export_articles", &json!({ "to": "Artikel.csv" })).unwrap_err().contains("ganzer Pfad"));

    // read in a price list: look, assign columns, leave out one row, take over
    let pl = dir.join("Preisliste Elektro AG.csv");
    std::fs::write(&pl, "Preisliste Elektro AG 2027\r\nE-Nr;Fabrikat;Teil;Brutto CHF;Netto CHF;Text\r\n101;Probe AG;PL-1;20.00;13.10;Motorschutz\r\n102;Probe AG;PL-2;60.00;48.30;Schütz\r\n103;ABB;S201-C16;12.00;9.90;LS\r\n").unwrap();
    assert!(w.ai_tool(z, "preview_price_list", &json!({ "file": "Preisliste.csv" })).unwrap_err().contains("ganzer Pfad"));
    let (p, _) = w.ai_tool(z, "preview_price_list", &json!({ "file": pl.display().to_string() })).unwrap();
    assert_eq!(p["header_row"], 1, "Kopfzeile unter dem Titel: {p}");
    assert_eq!(p["columns"][4]["title"], "Netto CHF");
    assert_eq!(p["columns"][4]["sample"][0], "13.10", "{p}");
    let cols = json!({ "0": "artikelnr", "1": "hersteller", "2": "typ", "3": "skip", "4": "preis", "5": "bezeichnung" });
    assert!(w.ai_tool(z, "preview_price_list", &json!({ "file": pl.display().to_string(), "columns": { "4": "nettopreis" } })).unwrap_err().contains("preis"));
    assert!(w.ai_tool(z, "preview_price_list", &json!({ "file": pl.display().to_string(), "columns": { "9": "preis" } })).unwrap_err().contains("6 Spalten"));
    let (p, line) = w.ai_tool(z, "preview_price_list", &json!({ "file": pl.display().to_string(), "columns": cols, "price_date": "2027-01-15" })).unwrap();
    assert_eq!(p["counts"]["new"], 3, "{p}");
    assert!(line.contains("3 neu"), "{line}");
    let abb = p["rows"].as_array().unwrap().iter().find(|r| r["title"].as_str().unwrap().contains("S201")).unwrap()["row"].clone();
    let (r, _) = w.ai_tool(z, "import_price_list", &json!({ "file": pl.display().to_string(), "columns": cols, "price_date": "2027-01-15", "skip_rows": [abb] })).unwrap();
    assert_eq!((r["added"].as_u64(), r["skipped"].as_u64()), (Some(2), Some(1)), "{r}");
    let (hit, _) = w.ai_tool(z, "search_article_master", &json!({ "query": "PL-1" })).unwrap();
    let a = find(&hit, "PL-1").unwrap();
    assert_eq!((a["price"].as_f64(), a["price_date"].as_str(), a["article_no"].as_str()), (Some(13.1), Some("2027-01-15"), Some("101")), "Nettopreis: {hit}");
    let (none, _) = w.ai_tool(z, "search_article_master", &json!({ "query": "S201-C16" })).unwrap();
    assert_eq!(none["found"], 0);
    // same header row next time: the assignment is remembered
    let (p, _) = w.ai_tool(z, "preview_price_list", &json!({ "file": pl.display().to_string() })).unwrap();
    assert_eq!((p["remembered"].as_bool(), p["columns"][4]["meaning"].as_str()), (Some(true), Some("preis")), "{p}");
    std::fs::write(dir.join("ohne-typ.csv"), "A;B\r\nx;1\r\n").unwrap();
    assert!(w.ai_tool(z, "import_price_list", &json!({ "file": dir.join("ohne-typ.csv").display().to_string(), "columns": { "0": "skip", "1": "preis" } })).unwrap_err().contains("'typ'"));

    // in mode "Fragen": search yes, write no
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().mode = Mode::Ask;
    assert!(w.ai_tool(z, "search_article_master", &json!({ "query": typ })).is_ok());
    assert!(w.ai_tool(z, "edit_article", &json!({ "id": typ, "set": { "price": 1 } })).unwrap_err().contains("wird nichts gezeichnet"));
    assert!(w.ai_tool(z, "delete_articles", &json!({ "ids": [typ] })).is_err());
    assert!(w.ai_tool(z, "preview_price_list", &json!({ "file": pl.display().to_string() })).is_ok());
    assert!(w.ai_tool(z, "import_price_list", &json!({ "file": pl.display().to_string() })).is_err());

    let specs = w.ai_tool_names(z);
    for t in ["search_article_master", "add_article", "edit_article", "delete_articles", "take_project_articles", "export_articles", "preview_price_list", "import_price_list"] {
        assert!(specs.iter().any(|s| s == t), "{t} fehlt");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
