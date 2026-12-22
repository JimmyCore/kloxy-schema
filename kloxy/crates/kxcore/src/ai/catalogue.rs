//! Internal operation inventory. Script access requires explicit review in addition to scope.
use super::register;
use kxsdk::api::tools::registry::{Reach, Spec};
use serde_json::{json, Value};
use std::collections::BTreeMap;

mod desktop;
mod dispatch;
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
    let callers = if script { vec!["agent", "legacyScript", "automation"] } else { vec!["agent"] };
    let result = script_result(spec.name).or_else(|| results::host_result(spec.name));
    json!({
        "version":1,"input":spec.schema(),"result":result,
        "scope":format!("{scope:?}"),"effect":effect,"permission":format!("{:?}",spec.need),
        "mode":if spec.reads(){"readOrPropose"}else{"propose"},
        "team":format!("{:?}",spec.team),"topic":format!("{:?}",spec.topic),
        "callers":callers,"plannerOnly":false,"catalogue":spec.catalogue,"script":script,"agent":true,"external":false,
        "units":"schema","error":"message","limits":limits(script || spec.name=="run_script")
    })
}

fn limits(script: bool) -> Value {
    let l = kxscript::Limits::default();
    let mut value = json!({"operationsPerDispatch":1});
    if script {
        value["script"] = json!({"calls":l.calls,"memoryBytes":l.memory,"timeMs":l.time.as_millis(),"logLines":l.log_lines});
    }
    value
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
        insert(format!("command.{}", command.id), desktop::command(command));
    }
    for (id, entry) in dispatch::entries() {
        insert(id, entry);
    }
    for (id, entry) in desktop::workflow() {
        insert(format!("workspace.{id}"), entry);
    }
    for contract in kxsdk::api::tools::engineering::plant_contracts() {
        let id = contract["id"].as_str().unwrap().to_owned();
        let mut entry = contract;
        entry["plannerOnly"] = json!(false);
        entry["external"] = json!(false);
        insert(id, entry);
    }
    for (id, entry) in &mut entries {
        entry["id"] = json!(id);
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
    text.push_str(include_str!("worker/context.d.ts"));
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
        let entries = inventory();
        assert_eq!(entries["dispatch.run_agents"]["permission"], "delegate");
        for spec in super::super::dispatch::tool_specs() {
            let entry = &entries[&format!("dispatch.{}", spec.name)];
            assert_eq!(entry["permission"], "dispatch");
            assert_eq!(entry["script"], false);
        }
        assert_eq!(entries["command.file.save"]["plannerOnly"], true);
        assert_eq!(entries["workspace.release_revision"]["effect"], "issue");
        assert_eq!(entries["command.edit.undo"]["effect"], "undo");
        assert_eq!(entries["command.edit.redo"]["effect"], "redo");
        assert_eq!(entries["tool.run_script"]["script"], false);
        for command in crate::commands::COMMANDS.iter() {
            let entry = &entries[&format!("command.{}", command.id)];
            assert_eq!(entry["plannerOnly"], command.ai.is_none());
            assert_eq!(entry["callers"].as_array().unwrap().contains(&json!("agentViaRunCommand")), command.ai.is_some());
        }
        for (id, entry) in &entries {
            assert_eq!(&entry["id"], id);
            assert_eq!(entry["version"], 1, "{id}");
            assert_eq!(entry["external"], false, "{id}");
            assert!(entry["plannerOnly"].is_boolean());
            assert!(entry["callers"].as_array().is_some_and(|v| !v.is_empty()), "{id}");
            for field in ["input", "result", "units", "error", "scope", "effect", "mode", "limits"] {
                assert!(!entry[field].is_null(), "{id} {field}");
            }
            if let Some(name) = id.strip_prefix("tool.") {
                assert_ne!(script_result(name).is_some(), results::host_result(name).is_some(), "{name}");
                assert_eq!(entry["script"], script_result(name).is_some(), "{name}");
            }
        }
        assert!(entries["tool.build_typicals"]["input"].to_string().contains("2-10V"));
        let mut snapshot = String::new();
        for (id, entry) in entries {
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
