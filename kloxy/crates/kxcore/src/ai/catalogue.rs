//! Internal operation inventory. Script access requires explicit review in addition to scope.
use super::register;
use kxsdk::api::tools::registry::{Reach, Spec};
use serde_json::{json, Value};
use std::collections::BTreeMap;

mod results;
pub(super) use results::script_result;

fn tool<C: ?Sized>(spec: &Spec<'_, C>) -> Value {
    let scope = spec.reach;
    let effect = match scope {
        Reach::Talk => "conversation",
        Reach::Lasting => "immediate",
        Reach::Sheet if spec.reads() => "read",
        Reach::Sheet => "proposal",
    };
    let script = super::script::in_scripts(spec.name);
    let limits = kxscript::Limits::default();
    json!({
        "version":1,"input":spec.schema(),"result":script_result(spec.name).unwrap_or("KloxyJson"),
        "scope":format!("{scope:?}"),"effect":effect,"permission":format!("{:?}",spec.need),
        "mode":if spec.reads(){"readOrPropose"}else{"propose"},
        "team":format!("{:?}",spec.team),"topic":format!("{:?}",spec.topic),
        "catalogue":spec.catalogue,"script":script,"agent":true,"external":false,
        "units":"schema","error":"message","limits":script.then(||json!({"calls":limits.calls,"memoryBytes":limits.memory,"timeMs":limits.time.as_millis()}))
    })
}

/// Keys are qualified to keep desktop commands distinct from tools with the same name.
pub fn inventory() -> BTreeMap<String, Value> {
    let mut entries = BTreeMap::new();
    let mut insert = |id: String, value: Value| assert!(entries.insert(id, value).is_none());
    for spec in kxsdk::api::tools::tools().iter() {
        insert(format!("tool.{}", spec.name), tool(spec));
    }
    for spec in register::tools().iter() {
        insert(format!("tool.{}", spec.name), tool(spec));
    }
    for command in crate::commands::COMMANDS.iter() {
        insert(
            format!("command.{}", command.id),
            json!({"version":1,"input":"string","result":"CommandOut","error":"message",
            "plannerOnly":command.ai.is_none(),"external":false,"caller":command.caller,"scope":command.scope,
            "onView":command.on_view,"native":command.kloxy,"numbering":command.ai.map(|a|a.numbering)}),
        );
    }
    for contract in kxsdk::api::tools::engineering::plant_contracts() {
        insert(contract["id"].as_str().unwrap().to_owned(), contract);
    }
    entries
}

/// Declarations describe data only. Receiving types never grants an executable capability.
pub fn declarations() -> Result<String, String> {
    let mut text = String::from("export type ContractVersion = 1;\n");
    for contract in kxsdk::api::tools::engineering::plant_contracts() {
        let name = match contract["id"].as_str() {
            Some("kx.plant.ensure") => "EnsurePlant",
            Some("kx.plant.pump") => "EnsurePump",
            _ => return Err("Unbekannte Operation".into()),
        };
        for (field, part) in [("input", "Input"), ("result", "Result"), ("error", "Error")] {
            let ty = kxscript::closed_type(&contract[field])?;
            text.push_str(&format!("export type {name}{part} = {ty};\n"));
        }
    }
    text.push_str(include_str!("worker/heating.d.ts"));
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_result_is_reviewed_and_inventory_is_pinned() {
        let types = declarations().unwrap();
        assert!(types.contains("EnsurePumpInput") && types.contains("EnsurePlantResult") && types.contains("protectedEdit"));
        for i in register::infos() {
            assert_eq!(script_result(i.name).is_some(), i.reach == Reach::Sheet && i.name != "run_script", "{}", i.name);
        }
        assert!(script_result("new_tool").is_none());
        for (name, _, _) in kxsdk::api::script_specs(&register::tools()) {
            assert!(!matches!(script_result(name), None | Some("KloxyJson" | "any" | "unknown")), "{name}");
        }
        assert!(inventory()["tool.build_typicals"]["input"].to_string().contains("2-10V"));
        let mut snapshot = String::new();
        for (id, entry) in inventory() {
            let digest = kxdocs::versions::digest(&serde_json::to_vec(&entry).unwrap());
            snapshot.push_str(&format!("{id} {} {digest}\n", entry["version"]));
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/ki/operation_versions.txt");
        if std::env::var_os("KX_WRITE_INVENTORY").is_some() {
            std::fs::write(&path, &snapshot).unwrap();
        }
        let previous = std::fs::read_to_string(path).unwrap().replace('\r', "");
        assert_eq!(previous, snapshot, "Review the changed operation definitions and versions");
    }
}
