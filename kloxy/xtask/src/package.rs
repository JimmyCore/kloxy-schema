//! Assemble a versioned offline Windows test distribution.
use crate::util::{self, Args};

pub fn run(args: &mut Args) -> Result<(), String> {
    let build = args.done().is_ok();
    let verify = args.value("--verify");
    let id = args.value("--id");
    args.done()?;
    let root = util::root();
    let mut node = util::cmd("node");
    node.current_dir(&root).arg("tools/package.mjs");
    match (verify, id) {
        (Some(path), Some(digest)) => util::status(node.arg("--verify").arg(path).arg(digest)),
        (None, None) if build && cfg!(windows) => {
            util::status(util::cmd("npm").current_dir(root.join("desktop")).args(["run", "build"]))?;
            util::status(util::cmd("cargo").current_dir(&root).env_remove("TAURI_CONFIG").env("CARGO_TARGET_DIR", root.join("target")).args([
                "build",
                "--locked",
                "-p",
                "kxdesk",
                "-p",
                "kxcli",
                "--features",
                "kxdesk/custom-protocol",
            ]))?;
            util::status(&mut node)
        }
        _ => Err("Build on Windows or supply --verify <directory> --id <digest>".into()),
    }
}
