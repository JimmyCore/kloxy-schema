//! A large project to measure on: the sample project copied plant by plant with the app's own copy operation, list
//! sheets written by the app's own list commands, saved as a kloxy project and as an EWF project. Built once per
//! machine and kept in the build folder; every measurement works on a copy.

use kxcore::projdata::CompanyDirHere;
use kxcore::Workspace;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Raised when the generator changes what it builds; older cached projects are then built again.
const GENERATOR: u32 = 3;

/// The sheets of the sample plant that are copied for every plant: supply, power section, PLC station, field devices,
/// safety chain and the cover.
const PLANT_SHEETS: [i64; 6] = [100, 101, 102, 103, 104, 105];

/// The plant code of the sample project; copies swap it for their own.
const SAMPLE_PLANT: &str = "L01";

/// The sheet the place and connect commands work on: written empty into the project so measuring it changes nothing
/// that was built.
pub const SCRATCH_SHEET: i64 = 9000;

/// The number of the first list sheet; the kinds follow in steps of a hundred.
const LIST_FIRST: i64 = 9100;

/// The list sheets the project gets, by kind. The terminal plan is left out: on the form of the company standard it
/// holds a handful of rows per sheet and would be more than half of a large project.
const LISTS: [&str; 3] = ["inhalt", "kabel", "stueck"];

/// How big a project to build.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    pub name: &'static str,
    /// at least so many sheets, lists included
    pub sheets: usize,
}

/// What the check measures.
pub const SMALL: Scale = Scale { name: "s50", sheets: 50 };
/// What the reference measures.
pub const FULL: Scale = Scale { name: "s500", sheets: 500 };

/// A plant of the project: its code and the number of its first sheet (the copy of sample sheet 100).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plant {
    pub code: String,
    pub first: i64,
}

impl Plant {
    /// The sheet that is the copy of sample sheet `sample` (100…105).
    pub fn sheet(&self, sample: i64) -> i64 {
        self.first + sample - PLANT_SHEETS[0]
    }
}

/// What was built, kept next to the project.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub generator: u32,
    pub sheets: usize,
    pub plants: Vec<Plant>,
    pub list_sheets: Vec<i64>,
}

/// A built project in the cache: the folder holds `Halle.ewf`, its twin `Halle.kxs` and what belongs to them.
pub struct Generated {
    pub dir: PathBuf,
    pub manifest: Manifest,
}

const NAME: &str = "Mehrzweckhalle_Nord";

impl Generated {
    /// A plant from the middle of the project, the one the commands are measured on.
    pub fn middle_plant(&self) -> &Plant {
        &self.manifest.plants[self.manifest.plants.len() / 2]
    }

    /// A copy of the project to work on, kloxy and EWF side by side; hold it as `_p`.
    pub fn working_copy(&self, tag: &str) -> Working {
        let temp = kxtest::Temp::new(tag);
        kxtest::copy_dir(&self.dir, temp.path());
        Working { temp }
    }
}

/// A copy of a built project.
pub struct Working {
    temp: kxtest::Temp,
}

impl Working {
    /// The kloxy project: what a user opens who works in kloxy.
    pub fn kxs(&self) -> PathBuf {
        self.temp.join(format!("{NAME}.kxs"))
    }

    /// The EWF project with its twin beside it: the twin is made again when it is not there.
    pub fn ewf(&self) -> PathBuf {
        self.temp.join(format!("{NAME}.ewf"))
    }

    /// Takes the twin away: the project is then as a user of MacSchema brings it, and opening it converts it.
    pub fn forget_twin(&self) {
        let _ = std::fs::remove_dir_all(self.kxs());
        let _ = std::fs::remove_dir_all(self.temp.join(format!("{NAME}.kx")));
    }
}

/// The company folder of the process: the own libraries, written once. A thread enters it for its tests.
pub fn firm() -> CompanyDirHere {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join("kxtest").join(format!("tempo-firma-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _here = CompanyDirHere::enter(&dir);
        kxcore::symbols::ensure_own_libraries();
        dir
    });
    CompanyDirHere::enter(dir)
}

/// Where built projects are kept: the build folder, next to what `cargo xtask clean` removes.
fn cache_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tempo")
}

/// The project of `scale`: from the cache, or built now. Several tests and processes may ask at once; one builds, the
/// others take what it made.
pub fn generated(scale: Scale) -> &'static Generated {
    static BUILT: Mutex<Vec<(&'static str, &'static Generated)>> = Mutex::new(Vec::new());
    let mut built = BUILT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, g)) = built.iter().find(|(n, _)| *n == scale.name) {
        return g;
    }
    let dir = cache_dir().join(format!("{}-g{GENERATOR}", scale.name));
    let manifest = read_manifest(&dir).filter(|m| m.generator == GENERATOR && m.sheets >= scale.sheets).unwrap_or_else(|| build_into(scale, &dir));
    forget_older(scale, &dir);
    let g: &'static Generated = Box::leak(Box::new(Generated { dir, manifest }));
    built.push((scale.name, g));
    g
}

/// Removes what older versions of the generator left for this scale.
fn forget_older(scale: Scale, current: &Path) {
    let prefix = format!("{}-g", scale.name);
    for e in std::fs::read_dir(current.parent().unwrap_or(current)).into_iter().flatten().flatten() {
        let path = e.path();
        if path != current && e.file_name().to_string_lossy().starts_with(&prefix) && !e.file_name().to_string_lossy().contains("building") {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

fn read_manifest(dir: &Path) -> Option<Manifest> {
    serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).ok()?).ok()
}

/// Builds the project in a folder of its own and moves it into place; whoever is first wins, the others use its result.
fn build_into(scale: Scale, dir: &Path) -> Manifest {
    let building = dir.with_extension(format!("building-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&building);
    std::fs::create_dir_all(&building).unwrap_or_else(|e| panic!("{}: {e}", building.display()));
    let manifest = build(scale, &building);
    std::fs::write(building.join("manifest.json"), serde_json::to_vec_pretty(&manifest).expect("manifest")).expect("write the manifest");
    if let Some(parent) = dir.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::remove_dir_all(dir);
    if std::fs::rename(&building, dir).is_err() {
        // another process was first
        let _ = std::fs::remove_dir_all(&building);
    }
    read_manifest(dir).unwrap_or(manifest)
}

/// Builds the project of `scale` into the empty folder `out`.
pub fn build(scale: Scale, out: &Path) -> Manifest {
    let _firm = firm();
    let src = kxtest::Projekt::mehrzweckhalle("tempo-build");
    let mut w = Workspace::open(src.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    assert!(w.doc.twin.is_some(), "the sample opens as its twin");

    // the plant of the sample is the first; copies follow in blocks of ten
    let mut plants = vec![Plant { code: SAMPLE_PLANT.into(), first: PLANT_SHEETS[0] }];
    let next_plant = |w: &mut Workspace, plants: &mut Vec<Plant>| {
        let code = format!("L{:02}", plants.len() + 1);
        let first = w.doc.page_nums().into_iter().max().unwrap_or(0).max(PLANT_SHEETS[5]) / 10 * 10 + 10;
        let (_, map) = w.pages_copy(&PLANT_SHEETS, Some(first), &[(SAMPLE_PLANT.to_string(), code.clone())]).unwrap_or_else(|e| panic!("copy plant {code}: {e}"));
        assert_eq!(map[0].1, first);
        plants.push(Plant { code, first });
    };

    // plants first, then the lists once: how many sheets they take is known only after they are written, and then
    // the plants still missing are added and the lists laid out again
    let clock = std::time::Instant::now();
    let first_batch = (scale.sheets / 14).max(1);
    for _ in 0..first_batch {
        next_plant(&mut w, &mut plants);
    }
    add_scratch_sheet(&mut w);
    let before_lists = w.doc.page_nums().len();
    write_lists(&mut w);
    let with_lists = w.doc.page_nums().len();
    let per_plant = ((with_lists - 7 - 1) as f64 / (plants.len() - 1) as f64).max(PLANT_SHEETS.len() as f64);
    eprintln!("tempo build: {} plants, {} sheets ({} of them lists) after {:.1?}", plants.len(), with_lists, with_lists - before_lists, clock.elapsed());
    let missing = (scale.sheets.saturating_sub(with_lists) as f64 / per_plant).ceil() as usize;
    for _ in 0..missing {
        next_plant(&mut w, &mut plants);
    }
    if missing > 0 {
        w.doc.list_rebuild().unwrap_or_else(|e| panic!("lists: {e}"));
    }
    while w.doc.page_nums().len() < scale.sheets {
        next_plant(&mut w, &mut plants);
        w.doc.list_rebuild().unwrap_or_else(|e| panic!("lists: {e}"));
    }
    let list_sheets = list_sheet_numbers(&w);
    eprintln!("tempo build: {} plants, {} sheets after {:.1?}", plants.len(), w.doc.page_nums().len(), clock.elapsed());

    // saved through the twin: the kloxy project and the EWF project it writes back to
    w.save_with(Some("the generator saves what it built")).unwrap_or_else(|e| panic!("save: {e}"));
    let sheets = w.doc.page_nums().len();
    kxtest::copy_dir(src.dir(), out);
    let _ = std::fs::remove_dir_all(out.join("Firma"));
    Manifest { generator: GENERATOR, sheets, plants, list_sheets }
}

fn add_scratch_sheet(w: &mut Workspace) {
    let form = w.doc.structure_info().default_form;
    assert!(!form.is_empty(), "the company standard gives a default form");
    w.page_new(SCRATCH_SHEET, "Messblatt", &form).unwrap_or_else(|e| panic!("scratch sheet: {e}"));
}

fn write_lists(w: &mut Workspace) {
    for (n, kind) in LISTS.iter().enumerate() {
        let at = LIST_FIRST + n as i64 * 100;
        w.list_add_sheet(kind, Some(at), None, None).unwrap_or_else(|e| panic!("list {kind}: {e}"));
    }
}

fn list_sheet_numbers(w: &Workspace) -> Vec<i64> {
    w.doc.page_nums().into_iter().filter(|n| *n >= LIST_FIRST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "budget: builds the project of the check once, cargo xtask check runs it with the budgets"]
    fn budget_the_generated_project_opens_on_both_sides_and_has_what_the_commands_need() {
        let _firm = firm();
        let g = generated(SMALL);
        let m = &g.manifest;
        assert!(m.sheets >= SMALL.sheets, "{m:?}");
        assert!(m.plants.len() >= 2 && !m.list_sheets.is_empty(), "{m:?}");
        let p = g.working_copy("tempo-small-open");
        let w = Workspace::open(&p.kxs());
        assert!(w.doc.is_open(), "{:?}", w.doc.error);
        assert_eq!(w.doc.page_nums().len(), m.sheets);
        let mid = g.middle_plant();
        assert!(w.doc.page_nums().contains(&mid.sheet(102)) && w.doc.page_nums().contains(&SCRATCH_SHEET));
        p.forget_twin();
        let t = Workspace::open(&p.ewf());
        assert!(t.doc.is_open() && t.doc.twin.is_some(), "{:?}", t.doc.error);
        assert_eq!(t.doc.page_nums().len(), m.sheets, "the EWF project has every sheet");
    }
}
