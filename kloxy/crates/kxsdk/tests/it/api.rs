//! Every Rust client enters the domain through the same namespace.
use std::path::Path;

fn count(dir: &Path) -> usize {
    let mut bypasses = 0;
    for entry in dir.read_dir().unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            bypasses += count(&path);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            for suffix in text.split(concat!("kxsdk", "::")).skip(1) {
                if !suffix.starts_with("api") {
                    eprintln!("{}", path.display());
                    bypasses += 1;
                }
            }
        }
    }
    bypasses
}

#[test]
fn no_client_bypasses_the_domain_api() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_eq!(count(&root.join("crates")) + count(&root.join("desktop/src-tauri/src")), 0);
}
