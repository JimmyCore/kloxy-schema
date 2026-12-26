//! One JSON request per process. Interactive approvals keep their own duplex pipe.
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

pub(super) fn cli(root: &Path, args: &[&str], input: Value, exit: i32) -> Value {
    request(Command::new(env!("CARGO_BIN_EXE_kloxy-cli")).current_dir(root), args, input, exit)
}

pub(super) fn request(cmd: &mut Command, args: &[&str], input: Value, exit: i32) -> Value {
    let mut child = cmd.args(args).arg("--json").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    if !input.is_null() {
        child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(exit), "{args:?} {out:?}");
    serde_json::from_slice(&out.stdout).unwrap_or_else(|err| panic!("{args:?}: {err} {out:?}"))
}

pub(super) fn heating(first: i64) -> (Value, Value) {
    let mut profile: Value = serde_json::from_str(include_str!("../../../kxcore/tests/it/ki/public_planning/company/Standard/standard.json")).unwrap();
    match first {
        100 => (),
        500 => profile["values"]["generation.sheet_structure"] = serde_json::from_str(include_str!("../../../kxcore/tests/it/ki/public_planning/compact.json")).unwrap(),
        _ => panic!("unknown starting sheet: {first}"),
    }
    let brief = serde_json::from_str(include_str!("../../../kxcore/tests/it/ki/public_planning/heating.json")).unwrap();
    (profile, brief)
}

pub(super) fn saved_tree(root: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut files = std::collections::BTreeMap::new();
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(saved_tree(&path));
        } else {
            files.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    files
}
