//! Output of pages: file names and opening a file with the system's program.

use std::path::Path;

/// File name for the output: schematic name, for a single page with the page number.
pub fn output_name(title: &str, page: Option<i64>, ext: &str) -> String {
    let t = title.trim_end_matches(".ewf").trim_end_matches(".ewd").trim_end_matches(".kxs");
    match page {
        Some(p) => format!("{t}_Blatt_{p}.{ext}"),
        None => format!("{t}.{ext}"),
    }
}

/// Opens a file with the system's program for it.
pub fn open_with_system(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd").args(["/C", "start", ""]).arg(path).spawn().map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn().map(|_| ())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn().map(|_| ())
    }
}
