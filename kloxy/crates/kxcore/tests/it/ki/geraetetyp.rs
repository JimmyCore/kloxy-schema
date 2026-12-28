//! Device types from documents on the sample project: the AI writes what it read from a pump's data sheet as a draft
//! type (all estimated), the editor confirms it; an article with a terminal picture gives a draft as well.

use kxagents::agents::Store;
use kxcatalog::{Author, Catalog, ConnRole, Connection, Meta, Origin, Product, Terminal};
use kxcore::devtype_edit::{from_article, load_type, save_type};
use kxcore::Workspace;
use serde_json::json;

fn open(tag: &str) -> (kxtest::Projekt, Workspace) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let firma = p.firma();
    kxcore::settings::update(&json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    (p, w)
}

#[test]
fn a_pump_data_sheet_gives_a_draft_type_the_editor_confirms() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (_p, mut w) = open("devtype-sheet");
    // every kind of work, signed in as someone who keeps the catalogue
    let _who = kxcore::users::SignedInHere::enter(kxcore::users::SignedIn::named("anna", "Anna Muster", &[kxcore::users::Role::Draw, kxcore::users::Role::Catalog]));
    let z = w.ai_new_task(7).unwrap();
    // what the data sheet of the circulation pump says: supply L, N, PE at 230 V AC; fault contact 11/12/14 as option
    let sheet = json!({
        "maker": "Muster", "typ": "UP 25-60", "name": "Umwälzpumpe",
        "connections": [
            { "name": "L", "volts": 230, "current": "ac" },
            { "name": "N", "volts": 230, "current": "ac" },
            { "name": "PE", "role": "pe" }
        ],
        "options": [{ "key": "stoermeldung", "label": "Störmeldung", "connections": [
            { "name": "11", "role": "contact_common", "volts": 250, "amps": 1 },
            { "name": "12", "role": "Öffner" },
            { "name": "14", "role": "Schliesser" }
        ]}]
    });
    let (r, line) = w.ai_tool(z, "draft_device_type", &sheet).unwrap();
    assert_eq!(r["id"], "geraet.muster-up-25-60", "{r}");
    assert_eq!(r["estimated"], 6);
    assert_eq!(line, "Gerätetyp UP 25-60 als Entwurf angelegt (6 Anschlüsse geschätzt)");

    let t = load_type(None, "geraet.muster-up-25-60").unwrap();
    let got: Vec<(&str, ConnRole, Option<f64>)> = t.connections.iter().map(|c| (c.name.as_str(), c.role, c.limits.volts)).collect();
    assert_eq!(got, [("L", ConnRole::L, Some(230.0)), ("N", ConnRole::N, Some(230.0)), ("PE", ConnRole::Pe, None)]);
    let fault: Vec<(&str, ConnRole)> = t.options[0].connections.iter().map(|c| (c.name.as_str(), c.role)).collect();
    assert_eq!(fault, [("11", ConnRole::ContactCommon), ("12", ConnRole::ContactBreak), ("14", ConnRole::ContactMake)]);
    assert_eq!(t.options[0].connections[0].limits.amps, Some(1.0));
    assert!(t.connections.iter().all(|c| c.origin == Origin::Estimated));

    // a type that exists is not overwritten by the AI
    let err = w.ai_tool(z, "draft_device_type", &sheet).unwrap_err();
    assert!(err.contains("gibt es schon") && err.contains("Gerätetyp"), "{err}");

    // the user confirms in the editor: from then on the values are entered
    let mut t = t;
    assert_eq!(kxcatalog::type_from::confirm(&mut t, None), 6);
    save_type(None, t, false).unwrap();
    assert_eq!(kxcatalog::type_from::estimated(&load_type(None, "geraet.muster-up-25-60").unwrap()), 0);

    assert!(w.ai_tool_names(z).iter().any(|s| s == "draft_device_type"));
}

#[test]
fn an_article_with_a_terminal_picture_gives_a_draft_type() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (p, _w) = open("devtype-article");
    let terminal = |name: &str, function: &str| Terminal { name: name.into(), function: function.into() };
    let product = Product {
        meta: Meta::new("prod.muster-sm24"),
        maker: "Muster".into(),
        typ: "SM24".into(),
        name: "Klappenantrieb".into(),
        connection: Some(Connection {
            supply: "24 V AC/DC".into(),
            signal: "0–10 V".into(),
            terminals: vec![terminal("1", "⊥"), terminal("2", "+24 V"), terminal("3", "Y"), terminal("5", "U")],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut cat = Catalog::open(&p.firma().join("Katalog"));
    cat.save_product(product.clone(), None, &Author("Test".into()), "neu").unwrap();
    let t = from_article(None, "SM24").unwrap();
    let got: Vec<(&str, ConnRole)> = t.connections.iter().map(|c| (c.name.as_str(), c.role)).collect();
    assert_eq!(got, [("1", ConnRole::Zero), ("2", ConnRole::Plus), ("3", ConnRole::SignalIn), ("5", ConnRole::SignalOut)]);
    assert_eq!(t.connections[2].limits.signals, ["0–10 V"]);
    assert!(from_article(None, "Gibt es nicht").unwrap_err().contains("gibt es im Katalog nicht"));
    let mut other = product;
    other.meta = Meta::new("prod.second-sm24");
    other.maker = "Second".into();
    cat.save_product(other, None, &Author("Test".into()), "neu").unwrap();
    assert!(from_article(None, "sm24").unwrap_err().contains("mehrdeutig"));
    assert_eq!(from_article(None, "prod.second-sm24").unwrap().maker, "Second");
}
