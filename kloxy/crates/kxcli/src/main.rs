//! Offline contract discovery. Project access requires a separately authorised job.
mod agent;
mod assertions;
mod candidate;
mod compare;
mod contracts;
mod control;
mod manifest;
mod project;
mod review;
mod sample;
use kxcore::ai::evidence::training::PRESETS;
use kxsdk::api::tools::engineering::{plant_contracts, EnsurePlant, EnsurePump, Operation};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::ExitCode;

type Response = Result<Value, (u8, &'static str)>;

fn read_json<T: serde::de::DeserializeOwned>(mut input: impl Read) -> Result<T, (u8, &'static str)> {
    let mut bytes = Vec::new();
    input.by_ref().take(65537).read_to_end(&mut bytes).map_err(|_| (2, "invalidInput"))?;
    if bytes.len() > 65536 {
        return Err((6, "inputLimit"));
    }
    serde_json::from_slice(&bytes).map_err(|_| (2, "invalidInput"))
}

fn check(id: &str, input: impl Read) -> Response {
    let envelope: Value = read_json(input)?;
    if envelope.as_object().is_none_or(|o| o.len() != 2 || !o.contains_key("input")) {
        return Err((2, "invalidInput"));
    }
    if envelope["version"] != 1 {
        return Err((2, "incompatibleVersion"));
    }
    let args = envelope["input"].clone();
    if id.starts_with("kx.job.") {
        contracts::validate(id, &args)?;
    } else {
        match id {
            EnsurePlant::ID => EnsurePlant::decode(1, args).map(|_| ()),
            EnsurePump::ID => EnsurePump::decode(1, args).map(|_| ()),
            _ => return Err((2, "unknownOperation")),
        }
        .map_err(|_| (2, "invalidInput"))?;
    }
    Ok(json!({"status":"completed","operation":id,"version":1,"verdict":"notEvaluated","executed":false}))
}

fn dispatch(args: &[&str], input: impl Read) -> Response {
    match args {
        ["agent", mode @ ("replay" | "check"), root] => candidate::replay(std::path::Path::new(root), *mode == "check"),
        ["agent", "skill"] => Ok(agent::skill()),
        ["agent", "contract"] | ["help", "agent"] => Ok(agent::contract()),
        ["agent", "plan", file, "--revision", base] => agent::plan(file, base, input),
        ["distribution"] => Ok(json!({"version":env!("CARGO_PKG_VERSION"),"contract":1,"worker":"embedded"})),
        ["init", path, "--profile", "Kloxy-CH"] => sample::init(path, input),
        ["isolation"] => {
            let mut report = kxcore::ai::worker::host::diagnostics().map_err(|_| (3, "workerIsolationUnavailable"))?;
            let sdk = kxcore::ai::script::script_types();
            let desktop = kxcore::ai::worker::host::application("return kx.list_pages();", &sdk, &["list_pages"], &Default::default(), |name, _| {
                if name != "list_pages" {
                    return Err("denied".into());
                }
                Ok(json!([{"page":101}]))
            });
            report["studioTools"] = json!(desktop.is_ok_and(|out| out.calls == 1 && out.value[0]["page"] == 101));
            if report.as_object().is_none_or(|values| values.values().any(|v| v != true)) {
                report["status"] = "blocked".into();
            }
            Ok(report)
        }
        ["check", "--job", root, "--entry", entry] => sample::check(root, entry),
        ["query", "--job", path, "--scope", "project", "--revision", base] => sample::query(path, base, input),
        ["restore", "--job", path, "--revision", base, "--copy", target] => sample::restore(path, base, target),
        ["resume", "--job", path, "--revision", base] => sample::resume(path, base),
        ["inspect", "--job", path, "--scope", "project"] => sample::inspect(path, false),
        ["diff", "--job", path, "--revision", head, "--against", prior, "--base", base] => compare::compare(path, head, prior, base),
        ["review", "--job", path, "--revision", rev, "--page", page, "--expect", digest] => review::review(path, rev, page, digest, None),
        ["review", "--job", path, "--revision", rev, "--page", page, "--expect", digest, "--against", source, "--base", base] => review::review(path, rev, page, digest, Some((source, base))),
        ["render", "--job", path, "--revision", base, "--page", page] => sample::render(path, base, page),
        ["test", "--job", path, "--revision", base] => assertions::run(path, base, input),
        ["validate", "--job", path] => sample::inspect(path, true),
        ["run", "--job", root, "--entry", entry, mode @ ("--preview" | "--draft")] => sample::run(root, entry, *mode == "--draft"),
        ["run", "--manifest", file, "--draft", "--expect", token] => manifest::dispatch(file, None, Some(true), Some(token), None),
        ["run", "--manifest", file, "--job", job, "--draft", "--expect", token] => manifest::dispatch(file, Some(job), Some(true), Some(token), None),
        ["run", "--manifest", file, "--review"] => control::run(file, None),
        ["run", "--manifest", file, "--job", job, "--review"] => control::run(file, Some(job)),
        ["check", "--manifest", file] => manifest::dispatch(file, None, None, None, None),
        ["run", "--manifest", file, mode @ ("--preview" | "--draft")] => manifest::dispatch(file, None, Some(*mode == "--draft"), None, None),
        ["run", "--manifest", file, "--job", job, mode @ ("--preview" | "--draft")] => manifest::dispatch(file, Some(job), Some(*mode == "--draft"), None, None),
        ["native", method @ ("profile" | "decisions"), file, args @ ..] => {
            use std::path::Path;
            let input = read_json(input)?;
            let target;
            let publish = match args {
                ["--preview"] => None,
                ["--copy", dir, "--expect", token] => {
                    target = std::path::absolute(dir).map_err(|_| (2, "invalidTarget"))?;
                    Some((target.as_path(), *token))
                }
                _ => return Err((2, "invalidMode")),
            };
            let draft = kxcore::jobs::ProjectDraft::open(Path::new(file)).map_err(|_| (2, "invalidProject"))?;
            if *method == "profile" { draft.profile(input, publish) } else { draft.decisions(input, publish) }.map_err(|_| (4, "reviewRefused"))
        }
        ["native", "exchange", source, target, args @ ..] => {
            use std::path::Path;
            let (template, form, mode) = match args {
                ["--basis", template, form, rest @ ..] => (Some(Path::new(template)), Some(Path::new(form)), rest),
                _ => (None, None, args),
            };
            let expected = match mode {
                ["--preview"] => None,
                ["--expect", token] => Some(*token),
                _ => return Err((2, "invalidExchange")),
            };
            let target = std::path::absolute(target).map_err(|_| (2, "invalidTarget"))?;
            kxcore::jobs::exchange_file(Path::new(source), &target, template, form, expected).map_err(|_| (4, "exchangeRefused"))
        }
        ["native", "types"] => Ok(json!({"version":1,"declarations":kxcore::ai::worker::native::TYPES})),
        ["native", "history", file] => kxcore::jobs::ProjectDraft::saved_revisions(std::path::Path::new(file)).map(|revisions| json!({"revisions":revisions})).map_err(|_| (2, "invalidHistory")),
        ["native", "restore", file, id, "--copy", target] => project::restore(file, id, target),
        ["native", method @ ("run" | "batch"), file, "--revision", base, "--attach", source, mode @ ("--preview" | "--preview-archive")] => {
            project::native(method, file, base, Some(source), *mode == "--preview-archive", None, input)
        }
        ["native", method @ ("run" | "batch"), file, "--revision", base, "--attach", source, mode @ ("--copy" | "--archive"), target, "--expect", token] => {
            project::native(method, file, base, Some(source), *mode == "--archive", Some((target, token)), input)
        }
        ["native", "verify", file, "--revision", base, "--preset", preset] => assertions::engineering(file, base, preset),
        ["native", "query", file, "--scope", "project", "--revision", base] => project::query(file, base, input),
        ["native", "products", file, "--revision", base, "--catalog", root, "--preview"] => project::products(file, base, root, None),
        ["native", "products", file, "--revision", base, "--catalog", root, "--copy", target, "--expect", token] => project::products(file, base, root, Some((target, token))),
        ["native", "pack", root, "--preview"] => kxcore::jobs::product_pack(std::path::Path::new(root), None).map_err(|_| (2, "invalidPack")),
        ["native", "pack", root, "--copy", target, "--expect", pin] => {
            let target = std::path::absolute(target).map_err(|_| (2, "invalidTarget"))?;
            kxcore::jobs::product_pack(std::path::Path::new(root), Some((&target, pin))).map_err(|_| (4, "packRefused"))
        }
        ["native", "info", file] => project::native_info(file),
        ["native", method @ ("run" | "batch"), file, "--revision", base, mode @ ("--preview" | "--preview-archive")] => {
            project::native(method, file, base, None, *mode == "--preview-archive", None, input)
        }
        ["native", method @ ("run" | "batch"), file, "--revision", base, mode @ ("--copy" | "--archive"), target, "--expect", token] => {
            project::native(method, file, base, None, *mode == "--archive", Some((target, token)), input)
        }
        ["open", file] => project::inspect(file),
        ["copy", file, "--job", target] => project::copy(file, target, None),
        ["copy", file, "--job", target, "--rename", id, label] => project::copy(file, target, Some((id, label))),
        ["example", preset, "--job", path] if PRESETS.contains(preset) => sample::drawing(path, preset),
        ["example", "heating", "--job", path] => sample::create(path, input),
        ["capabilities"] => {
            let available = sample::isolated();
            let mut projects = vec!["open", "openKxs", "openEwf", "copy", "renameOnCopy", "nativeInfo", "nativeQuery", "nativeHistory", "nativeRestore", "nativeTypes", "nativeVerify"];
            if available {
                projects.extend(["nativePreview", "nativeCopy", "nativeArchive", "nativeAttach"]);
            }
            Ok(
                json!({"agent":agent::contract(),"version":1,"execution":available,"executionScope":"privateHeatingV1","jobs":contracts::ids(),"context":["evidence","overview","assembly","resolve","search","trace","explain","readiness","intake","impact"],"manifest":available,"freshManifestDrawings":if available {vec!["drawMixed"]}else{vec![]},"nativeProjects":projects,"examples":std::iter::once("heating").chain(PRESETS.iter().copied()).collect::<Vec<_>>(),"operations":if available {vec![EnsurePlant::ID,EnsurePump::ID]}else{vec![]},"contracts":[EnsurePlant::ID,EnsurePump::ID]}),
            )
        }
        ["describe" | "help", id] if id.starts_with("kx.job.") => contracts::describe(id),
        ["describe" | "help", id] => plant_contracts().into_iter().find(|entry| entry["id"] == *id).ok_or((2, "unknownOperation")),
        ["check-input", id] => check(id, input),
        ["types"] => kxcore::ai::catalogue::declarations().map(|types| json!({"version":1,"declarations":types})).map_err(|_| (1, "schemaError")),
        ["help"] | ["--help"] | [] => Ok(
            json!({"jobs":contracts::ids(),"presets":PRESETS,"commands":["agent replay <new-directory>","agent check <directory>","agent contract","agent skill","agent plan <project.kxp> --revision <revision>","distribution","review --job <directory> --revision <revision> --page <number> --expect <sha256> [--against <directory> --base <revision>]","run --manifest <file> [--job <directory>] --review","check --manifest <file>","run --manifest <file> [--job <directory>] --preview|--draft [--expect <previewId>]","isolation","check --job <directory> --entry <relative.ts>","run --job <directory> --entry <relative.ts> --preview|--draft","init <new-directory> --profile Kloxy-CH","inspect --job <directory> --scope project","restore --job <directory> --revision <revision> --copy <new-directory>","resume --job <directory> --revision <revision>","query --job <directory> --scope project --revision <revision>","validate --job <directory>","diff --job <directory> --revision <revision> --against <directory> --base <revision>","render --job <directory> --revision <revision> --page <number>","test --job <directory> --revision <revision>","native types","native verify <project.kxp> --revision <revision> --preset <preset>","native profile|decisions <project> --preview|--copy <new-directory> --expect <token>","native exchange <source> <new-target> [--basis <template> <form>] --preview|--expect <token>","native pack <catalog> --preview|--copy <new-directory> --expect <pin>","native info <project.kxp>","native products <project.kxp> --revision <revision> --catalog <directory> --preview|--copy <directory> --expect <previewId>","native query <project.kxp> --scope project --revision <revision>","native history <project.kxp>","native restore <project.kxp> <id> --copy <new-directory>","native run|batch <project.kxp> --revision <revision> [--attach <standalone.kxs>] --preview|--preview-archive","native run|batch <project.kxp> --revision <revision> [--attach <standalone.kxs>] --copy|--archive <new-directory> --expect <previewId>","open <project.kxp|drawing.kxs|drawing.ewf>","copy <project.kxp> --job <new-directory> [--rename <drawing-id> <label>]","example heating --job <new-directory>","example <preset> --job <new-directory>","capabilities","describe <id>","types","check-input <id>"],"input":{"version":1,"input":"stdin JSON","contextExample":{"op":"intake","target":"principle","key":"H01","required":["pump"]}},"executionScope":"privateHeatingV1"}),
        ),
        ["run" | "init" | "open" | "resume" | "restore" | "discard", ..] => Err((3, "executionUnavailable")),
        _ => Err((2, "invalidArguments")),
    }
}

fn main() -> ExitCode {
    kxcore::ai::worker::host::enter();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut args: Vec<_> = args.iter().map(|s| s.to_str().unwrap_or("")).collect();
    if args.last() == Some(&"--json") {
        args.pop();
    }
    let (code, value) = match dispatch(&args, std::io::stdin()) {
        Ok(value) if value["status"] == "invalid" => (2, value),
        Ok(value) if value["status"] == "blocked" => (5, value),
        Ok(value) => (0, value),
        Err((code, error)) => (code, json!({"status":"failed","code":error})),
    };
    if writeln!(std::io::stdout().lock(), "{value}").is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_checks_never_execute() {
        for contract in plant_contracts() {
            let id = contract["id"].as_str().unwrap();
            let request = json!({"version":1,"input":contract["example"]}).to_string();
            let result = dispatch(&["check-input", id], request.as_bytes()).unwrap();
            assert_eq!(result["executed"], false);
            assert_eq!(dispatch(&["describe", id], &[][..]).unwrap(), contract);
        }
        assert!(dispatch(&["types"], &[][..]).is_ok());
        assert_eq!(dispatch(&["run", "--draft"], &[][..]), Err((3, "executionUnavailable")));
        assert_eq!(check(EnsurePump::ID, &[0u8; 65537][..]), Err((6, "inputLimit")));
        assert_eq!(check(EnsurePump::ID, br#"{"version":2,"input":{}}"#.as_slice()), Err((2, "incompatibleVersion")));
    }
}
