//! Applying the rule to the whole project.

use super::pattern::*;
use crate::project::rec_index;
use crate::session::xref::master_of;
use crate::session::Session;
use kxmodel::placing::split_tag;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Sheet, column, height from the top, x.
pub(super) type PlaceKey = (i64, i64, f64, f64);

/// A unit: main symbol, its sub-symbols, its tag record and where it stands.
struct Unit {
    master: i64,
    subs: Vec<i64>,
    ken: i64,
    letter: String,
    anl: String,
    ort: String,
    kind: String,
    key: PlaceKey,
}

impl Session {
    /// Applies the rule "Nach Pfad" to the whole project (see module description). Empty if everything is already right.
    pub fn apply_path_tags(&mut self, fixed: &HashSet<kxmodel::DeviceId>, opts: &PathTagOptions) -> std::io::Result<PathTagReport> {
        let fixed: HashSet<i64> = fixed.iter().map(|d| d.as_i64()).collect();
        let fixed = &fixed;
        let pattern = opts.pattern.as_str();
        let mut rep = PathTagReport::default();
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let principle: HashSet<i64> = nums.iter().copied().filter(|n| self.is_principle_sheet(*n)).collect();
        if opts.split_strips {
            self.split_strips_by_path(fixed, &principle);
        }
        let Some(p) = self.project() else { return Ok(rep) };
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        // tag records by number (Project::ken searches linearly: too expensive with 3500 symbols and 800 tags
        // for a run after every change)
        let ken_rec: HashMap<i64, &crate::raw::Record> = p.kens().map(|r| (rec_index(r), r)).collect();
        // sub-symbols per main symbol
        let mut subs: HashMap<i64, Vec<i64>> = HashMap::new();
        for s in p.symbols() {
            if let Some(m) = master_of(s) {
                subs.entry(m).or_default().push(rec_index(s));
            }
        }
        let mut units: Vec<Unit> = Vec::new();
        let mut seen_ken: HashSet<i64> = HashSet::new();
        // sorted by position, so that for devices (not terminals) the first main symbol counts
        let mut syms: Vec<(&crate::raw::Record, PlaceKey)> = p
            .symbols()
            .map(|s| {
                let pge: i64 = s.get_str("pge").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                let page = page_num.get(&pge).copied().unwrap_or(0);
                let col: i64 = s.get_str("lage").and_then(|l| l.split('.').nth(1).and_then(|c| c.trim().parse().ok())).unwrap_or(0);
                let pt = s.get("pt").map(|l| crate::num::parse_nums(l.value())).unwrap_or_default();
                (s, (page, col, pt.get(1).copied().unwrap_or(0.0), pt.first().copied().unwrap_or(0.0)))
            })
            .collect();
        syms.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for (s, key) in syms {
            let kind = s.get_str("kind").unwrap_or_default().trim().to_string();
            if !kind.starts_with('M') || (kind.contains("Kab") && !opts.cables) || kind.contains("Abb") || principle.contains(&key.0) || key.0 == 0 || key.1 == 0 {
                continue;
            }
            let Some(ken) = s.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()) else { continue };
            if fixed.contains(&ken) {
                continue;
            }
            let Some(kr) = ken_rec.get(&ken) else { continue };
            let (letter, _) = split_tag(&kr.get_str("txt").unwrap_or_default());
            if letter.is_empty() || !letter.chars().all(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            // a strip with several main terminals is one unit, unless it is split
            let terminal = kind.contains("Kle") && opts.split_strips;
            if !terminal && !seen_ken.insert(ken) {
                continue;
            }
            let master = rec_index(s);
            units.push(Unit {
                master,
                subs: subs.get(&master).cloned().unwrap_or_default(),
                ken,
                letter,
                anl: kr.get_str("anl").unwrap_or_default(),
                ort: kr.get_str("ort").unwrap_or_default(),
                kind,
                key,
            });
        }
        // tags in use of the devices that do not take part (cables, fixed ...)
        let taking: HashSet<i64> = units.iter().map(|u| u.ken).collect();
        // (interruption points carry the tag of their source device and occupy nothing)
        let reserved: HashSet<(String, String, String)> = p
            .kens()
            .filter(|r| !taking.contains(&rec_index(r)) && !r.get_str("kind").is_some_and(|k| k.contains("Abb") && !k.trim().starts_with('M')))
            .map(|r| (r.get_str("txt").unwrap_or_default().trim().to_ascii_uppercase(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default()))
            .collect();
        // per tag record: the first unit keeps it, further ones (split strips) get a new one
        let mut first_of: HashMap<i64, usize> = HashMap::new();
        for (i, u) in units.iter().enumerate() {
            first_of.entry(u.ken).or_insert(i);
        }
        let base_of = |u: &Unit| path_base(pattern, &u.letter, u.key.0, u.key.1);
        let cur_of = |u: &Unit| ken_rec.get(&u.ken).and_then(|r| r.get_str("txt")).unwrap_or_default().trim().to_string();
        let mut name: Vec<String> = vec![String::new(); units.len()];
        if opts.reorder {
            // names per group (plant, place, base name): several get .1, .2 in reading order
            let mut groups: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
            for (i, u) in units.iter().enumerate() {
                groups.entry((u.anl.clone(), u.ort.clone(), base_of(u))).or_default().push(i);
            }
            for ((anl, ort, base), mut v) in groups {
                v.sort_by(|a, b| (units[*a].key.2, units[*a].key.3).partial_cmp(&(units[*b].key.2, units[*b].key.3)).unwrap_or(std::cmp::Ordering::Equal));
                let free = |t: &str| !reserved.contains(&(t.to_ascii_uppercase(), anl.clone(), ort.clone()));
                if v.len() == 1 && free(&base) {
                    name[v[0]] = base;
                    continue;
                }
                let mut k = 1;
                for i in v {
                    while !free(&format!("{base}.{k}")) {
                        k += 1;
                    }
                    name[i] = format!("{base}.{k}");
                    k += 1;
                }
            }
        } else {
            // stable: fitting tags stay (on a tie the older device), the others in reading order
            // get the base name or the smallest free index
            let mut taken: HashSet<(String, String, String)> = reserved.clone();
            let mut todo: Vec<usize> = Vec::new();
            let mut by_age: Vec<usize> = (0..units.len()).collect();
            by_age.sort_by_key(|i| units[*i].master);
            for i in by_age {
                let u = &units[i];
                let cur = cur_of(u);
                if first_of[&u.ken] == i && fits_base(&cur, &base_of(u)) && taken.insert((cur.to_ascii_uppercase(), u.anl.clone(), u.ort.clone())) {
                    name[i] = cur;
                } else {
                    todo.push(i);
                }
            }
            todo.sort_by(|a, b| units[*a].key.partial_cmp(&units[*b].key).unwrap_or(std::cmp::Ordering::Equal));
            for i in todo {
                let u = &units[i];
                let base = base_of(u);
                let mut cand = base.clone();
                let mut k = 1;
                while !taken.insert((cand.to_ascii_uppercase(), u.anl.clone(), u.ort.clone())) {
                    cand = format!("{base}.{k}");
                    k += 1;
                }
                name[i] = cand;
            }
        }
        let changes: Vec<usize> = (0..units.len())
            .filter(|i| {
                let u = &units[*i];
                first_of[&u.ken] != *i || cur_of(u) != name[*i]
            })
            .collect();
        if changes.is_empty() {
            return Ok(rep);
        }
        let old_text: HashMap<usize, String> = changes.iter().map(|i| (*i, cur_of(&units[*i]))).collect();
        // step 1: free the records that are renamed
        let mut tmp: Vec<(i64, String, i64)> = Vec::new();
        for i in changes.iter().filter(|i| first_of[&units[**i].ken] == **i) {
            tmp.push((units[*i].ken, format!("~{}", units[*i].ken), 0));
        }
        self.apply_ken_renames(&tmp)?;
        // step 2: split strips onto records of their own, then set all names
        let mut final_names: Vec<(i64, String, i64)> = Vec::new();
        let mut moved: Vec<(i64, i64)> = Vec::new();
        let mut strips: HashSet<i64> = HashSet::new();
        for &i in &changes {
            let u = &units[i];
            let num = split_tag(&name[i]).1.unwrap_or(1);
            if first_of[&u.ken] == i {
                final_names.push((u.ken, name[i].clone(), num));
                // only split strips get new terminal numbers; a renamed one keeps its own
                if u.kind.contains("Kle") && opts.split_strips {
                    strips.insert(u.ken);
                }
                continue;
            }
            let Some(p) = self.project_mut() else { break };
            let nk = p.intern_ken(&format!("~new{}", u.master), &u.kind, &u.anl, &u.ort);
            for s in std::iter::once(u.master).chain(u.subs.iter().copied()) {
                if let Some(mut r) = p.sym(s).cloned() {
                    r.set_ordered("ken", &nk.to_string(), crate::project::SYM_ORDER);
                    p.put_sym(r);
                    p.ken_used_delta(u.ken, -1);
                    p.ken_used_delta(nk, 1);
                }
            }
            moved.push((u.master, nk));
            final_names.push((nk, name[i].clone(), num));
            strips.insert(nk);
            strips.insert(u.ken);
        }
        // interruption points with the old tag of a renamed device (of strips that were not split) follow
        let mut follow: HashMap<(String, String, String), String> = HashMap::new();
        let mut split: HashSet<i64> = HashSet::new();
        for &i in &changes {
            if first_of[&units[i].ken] != i {
                split.insert(units[i].ken);
            }
        }
        for &i in &changes {
            let u = &units[i];
            if first_of[&u.ken] == i && !split.contains(&u.ken) && !old_text[&i].is_empty() {
                follow.insert((old_text[&i].to_ascii_uppercase(), u.anl.clone(), u.ort.clone()), name[i].clone());
            }
        }
        if let Some(p) = self.project() {
            for r in p.kens().filter(|r| r.get_str("kind").is_some_and(|k| k.contains("Abb") && !k.trim().starts_with('M'))) {
                let key = (r.get_str("txt").unwrap_or_default().trim().to_ascii_uppercase(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default());
                if let Some(nn) = follow.get(&key) {
                    final_names.push((rec_index(r), nn.clone(), split_tag(nn).1.unwrap_or(1)));
                }
            }
        }
        self.apply_ken_renames(&final_names)?;
        // the tag field of the moved main symbols shows the new record
        for (master, nk) in moved {
            let Some(p) = self.project() else { break };
            let Some(kr) = p.ken(nk).cloned() else { continue };
            for n in &nums {
                let hits: Vec<usize> = self.pages[n].doc.objects.iter().enumerate().filter(|(_, o)| o.raw_kind() == "sKen" && o.raw_int("sym") == Some(master)).map(|(i, _)| i).collect();
                if hits.is_empty() {
                    continue;
                }
                let t = self.display_tag(&kr, *n);
                let doc = self.doc_mut(*n).expect("Blatt geladen");
                let enc = doc.enc;
                for i in hits {
                    let o = &mut doc.objects[i];
                    o.set_text(&t, enc);
                    crate::session::fit_rect(o, &t);
                }
            }
        }
        for i in &changes {
            rep.renamed.push((old_text[i].clone(), name[*i].clone()));
        }
        rep.renamed.retain(|(a, b)| a != b);
        // terminals of the changed strips in running order
        for k in strips {
            rep.terminals += self.number_terminals("Kle_X", Some(crate::devices::device_id(k)), 1, true, "")?;
        }
        Ok(rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample() -> Option<(Session, PathBuf)> {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        if !src.exists() {
            return None;
        }
        let dir = std::env::temp_dir().join(format!("ms-pathtags-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dst = dir.join("Schema_A3.ewf");
        std::fs::create_dir_all(&dst).unwrap();
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            if e.path().is_file() {
                std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
            }
        }
        Some((Session::open(&dst).unwrap(), dir))
    }

    /// The rule as it was first built: reorder the index, cables running, split strips.
    fn old_style() -> PathTagOptions {
        PathTagOptions { pattern: String::new(), reorder: true, split_strips: true, cables: false }
    }

    fn tags(s: &Session) -> Vec<String> {
        let mut v: Vec<String> = s.project().unwrap().kens().filter_map(|r| r.get_str("txt")).map(|t| t.trim().to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn devices_and_strips_follow_their_path() {
        let Some((mut s, _dir)) = sample() else { return };
        let rep = s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        let t = tags(&s);
        // M1 is on sheet 11, path 4; Q1 on sheet 10, path 1
        assert!(t.contains(&"11M4".to_string()), "{t:?}");
        assert!(t.contains(&"10Q1".to_string()), "{t:?}");
        // the strip X1 (today over several paths) is split
        assert!(t.contains(&"10X1".to_string()) && t.contains(&"11X2".to_string()), "{t:?}");
        // cables stay running
        assert!(t.contains(&"W1".to_string()), "{t:?}");
        assert!(!rep.renamed.is_empty());
        // no duplicate tags per plant and place
        let p = s.project().unwrap();
        let mut keys: Vec<(String, String, String)> =
            p.kens().map(|r| (r.get_str("txt").unwrap_or_default(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default())).filter(|k| !k.0.is_empty()).collect();
        let n = keys.len();
        keys.sort();
        keys.dedup();
        let all: Vec<(String, String, String, i64, String)> = p
            .kens()
            .map(|r| (r.get_str("txt").unwrap_or_default(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default(), rec_index(r), r.get_str("kind").unwrap_or_default()))
            .collect();
        // interruption points show the tag of their source device: F2 became 12F1
        assert!(all.iter().filter(|a| a.4 == "lAbb").all(|a| a.0 == "12F1"), "{all:?}");
        let all: Vec<_> = all.into_iter().filter(|a| !a.4.contains("Abb")).collect();
        let dups: Vec<_> = all.iter().filter(|a| all.iter().filter(|b| b.0 == a.0 && b.1 == a.1 && b.2 == a.2 && !a.0.is_empty()).count() > 1).collect();
        assert!(dups.is_empty(), "doppeltes Kennzeichen: {dups:?}");
        let _ = (keys, n);
        // second run: nothing left to do
        assert_eq!(s.apply_path_tags(&HashSet::new(), &old_style()).unwrap(), PathTagReport::default());
    }

    #[test]
    fn index_appears_and_disappears() {
        let Some((mut s, _dir)) = sample() else { return };
        s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        // sheet 12, path 2: are there three main terminals below each other? Count the 12X2 strips
        let x122: Vec<String> = tags(&s).into_iter().filter(|t| t.starts_with("12X2")).collect();
        assert!(x122.len() >= 2 && x122.iter().all(|t| t.contains('.')), "mehrere Leisten in einem Pfad brauchen einen Index: {x122:?}");
        // delete all but one: the index drops
        let p = s.project().unwrap();
        let masters: Vec<i64> = p.symbols().filter(|r| r.get_str("lage").is_some_and(|l| l.trim() == "12.2") && r.get_str("kind").is_some_and(|k| k.trim() == "MKle_X")).map(rec_index).collect();
        assert!(masters.len() >= 2);
        for m in &masters[1..] {
            let (pg, objs) = s.locate_sym_slots(*m).unwrap();
            s.delete_objects_slots(pg, &objs);
        }
        s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        let x122: Vec<String> = tags(&s).into_iter().filter(|t| t.starts_with("12X2")).collect();
        assert!(x122.contains(&"12X2".to_string()), "{x122:?}");
    }

    #[test]
    fn fixed_tags_stay_and_block_their_name() {
        let Some((mut s, _dir)) = sample() else { return };
        let p = s.project().unwrap();
        let m1 = p.kens().find(|r| r.get_str("txt").is_some_and(|t| t.trim() == "M1")).map(rec_index).unwrap();
        let fixed: HashSet<kxmodel::DeviceId> = [crate::devices::device_id(m1)].into_iter().collect();
        s.apply_path_tags(&fixed, &old_style()).unwrap();
        assert!(tags(&s).contains(&"M1".to_string()));
    }

    /// Strip -X1 in the ventilation demo: one main terminal in path 2, terminals 1-4 there (the fourth just in path 3), 5-8 as
    /// sub-terminals standing apart in path 5 at the second motor. By the rule: -101X2 with 1-4 and -101X5 with 1-4, the new
    /// main terminal shows its name on the sheet; a second run changes nothing.
    #[test]
    fn subs_in_another_path_become_their_own_strip() {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Lueftung_Buero.ewf");
        if !src.exists() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ms-pathtags-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dst = dir.join("Lueftung_Buero.ewf");
        std::fs::create_dir_all(&dst).unwrap();
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
        }
        let mut s = Session::open(&dst).unwrap();
        s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        let t = tags(&s);
        assert!(t.contains(&"101X2".to_string()) && t.contains(&"101X5".to_string()) && !t.contains(&"X1".to_string()), "{t:?}");
        // per strip its terminals 1-4, in reading order
        let p = s.project().unwrap();
        let ken_of = |name: &str| p.kens().find(|r| r.get_str("txt").is_some_and(|x| x.trim() == name)).map(rec_index).unwrap();
        for strip in ["101X2", "101X5"] {
            let k = ken_of(strip);
            let mut v: Vec<(f64, String, String)> = p
                .symbols()
                .filter(|r| r.get_str("ken").is_some_and(|x| x.trim().parse::<i64>().ok() == Some(k)))
                .map(|r| (crate::num::parse_nums(r.get("pt").unwrap().value())[0], r.get_str("ans").unwrap_or_default().trim().to_string(), r.get_str("kind").unwrap_or_default().trim().to_string()))
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(v.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "4"], "{strip}: {v:?}");
            assert_eq!(v.iter().filter(|x| x.2.starts_with('M')).count(), 1, "{strip}: genau eine Hauptklemme {v:?}");
            assert!(v[0].2.starts_with('M'), "{strip}: die erste Klemme ist die Hauptklemme {v:?}");
        }
        let on_sheet: Vec<String> = s.doc(101).unwrap().objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).map(|x| x.trim().to_string()).collect();
        assert!(on_sheet.iter().any(|x| x == "-101X5"), "Name der neuen Leiste auf dem Blatt: {on_sheet:?}");
        assert!(s.apply_path_tags(&HashSet::new(), &old_style()).unwrap().renamed.is_empty(), "zweiter Lauf ändert nichts");
        // saved and reopened: the same
        s.save().unwrap();
        let s2 = Session::open(&dst).unwrap();
        assert_eq!(tags(&s2), tags(&s));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The pattern is adjustable: `{bk}{blatt}{pfad}` gives M114 instead of 11M4; patterns without tag letter or path
    /// are rejected; tags with the sheet in front are split correctly.
    #[test]
    fn pattern_is_adjustable() {
        assert_eq!(path_base("", "M", 101, 2), "101M2");
        assert_eq!(path_base("{bk}{blatt}{pfad}", "M", 101, 2), "M1012");
        assert_eq!(path_base("{blatt}.{bk}{pfad}", "X", 400, 2), "400.X2");
        assert!(check_pattern("{blatt}{pfad}").is_err() && check_pattern("{blatt}-{bk}{pfad}").is_err());
        assert!(check_pattern("{blatt}_{bk}{pfad}").is_ok());
        assert_eq!(split_tag("101M2"), ("M".to_string(), Some(2)));
        assert_eq!(split_tag("-101X2.1"), ("X".to_string(), Some(2)));
        assert_eq!(split_tag("K12"), ("K".to_string(), Some(12)));
        let Some((mut s, dir)) = sample() else { return };
        s.apply_path_tags(&HashSet::new(), &PathTagOptions { pattern: "{bk}{blatt}{pfad}".into(), ..old_style() }).unwrap();
        assert!(tags(&s).contains(&"M114".to_string()), "{:?}", tags(&s));
        // switched to the default: the same devices, sheet in front
        s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        let t = tags(&s);
        assert!(t.contains(&"11M4".to_string()) && !t.contains(&"M114".to_string()), "{t:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Default (like a finished project "Nach Pfad"): a fitting tag stays, also with an index; an
    /// unfitting one gets the base name; a second equal device in the path gets the smallest free index.
    #[test]
    fn stable_index_keeps_fitting_tags() {
        assert!(fits_base("714W4.2", "714W4") && fits_base("714w4", "714W4") && !fits_base("714W41", "714W4") && !fits_base("714W4.", "714W4") && !fits_base("714W4.01", "714W4"));
        let Some((mut s, dir)) = sample() else { return };
        let opts = PathTagOptions::default();
        s.apply_path_tags(&HashSet::new(), &opts).unwrap();
        assert!(tags(&s).contains(&"11M4".to_string()), "{:?}", tags(&s));
        assert_eq!(s.apply_path_tags(&HashSet::new(), &opts).unwrap(), PathTagReport::default(), "zweiter Lauf ändert nichts");
        let ken_of = |s: &Session, t: &str| s.project().unwrap().kens().find(|r| r.get_str("txt").is_some_and(|x| x.trim() == t)).map(rec_index).unwrap();
        // index fits the place: stays (labels in the plant stay valid)
        let m = ken_of(&s, "11M4");
        s.apply_ken_renames(&[(m, "11M4.3".into(), 4)]).unwrap();
        assert!(s.apply_path_tags(&HashSet::new(), &opts).unwrap().renamed.is_empty());
        assert!(tags(&s).contains(&"11M4.3".to_string()));
        // does not fit (other path): gets the base name
        s.apply_ken_renames(&[(m, "11M7".into(), 7)]).unwrap();
        let rep = s.apply_path_tags(&HashSet::new(), &opts).unwrap();
        assert_eq!(rep.renamed, vec![("11M7".to_string(), "11M4".to_string())]);
        // cables count by path
        assert!(!tags(&s).contains(&"W1".to_string()), "{:?}", tags(&s));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn header_modes() {
        assert_eq!(mode_pattern("bks_pre_upr"), Some("{blatt}{bk}{pfad}"));
        assert_eq!(mode_pattern("kbs_pre"), Some("{bk}{blatt}{pfad}"));
        assert_eq!(mode_pattern("knn_pre_anl_upr_din"), None);
        assert_eq!(mode_pattern("man"), None);
    }
}
