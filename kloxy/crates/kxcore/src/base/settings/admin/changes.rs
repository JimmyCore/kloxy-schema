//! What differs between two states of the company layer, setting by setting, and between the files that go with it.

use super::super::catalog::ALL;
use super::super::cx::{CompanyData, Cx};
use super::super::def::Scope;
use super::super::view::find;
use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::{Change, ChangeKind, Standard};
use serde_json::Value;

/// The company layer as a set of files holds it, for a comparison.
fn data(dir: &std::path::Path, standard: Option<&Standard>, profile: Option<&CompanyProfile>) -> CompanyData {
    CompanyData { dir: dir.to_path_buf(), standard: standard.cloned(), profile: profile.cloned(), error: None }
}

/// The values and locks that differ between `old` and `new`, each with the key of its setting. A value the registry has
/// no setting for is named by its key in the standard (`values`) or the field of the file (`standard.…`, `company.…`).
pub fn between(old: &CompanyData, new: &CompanyData) -> Vec<Change> {
    // a file that is not there yet holds the defaults, so creating it is no change of every value
    let complete = |c: &CompanyData| CompanyData { standard: Some(c.standard.clone().unwrap_or_default()), profile: Some(c.profile.clone().unwrap_or_default()), ..c.clone() };
    let (old, new) = (&complete(old), &complete(new));
    let (a, b) = (Cx::over(old.clone()), Cx::over(new.clone()));
    let mut out = Vec::new();
    for d in ALL.iter().filter(|d| d.has_scope(Scope::Company)) {
        let key = d.meta().key;
        let (x, y) = (d.layer_json(Scope::Company, &a), d.layer_json(Scope::Company, &b));
        let (lx, ly) = (old.locks(key), new.locks(key));
        // fixing a value that was never set shows the default as its value: that is the lock, not a change of the value
        let only_the_lock = lx != ly && x.is_none() && y.as_ref() == Some(&d.default_json());
        if x != y && !only_the_lock {
            out.push(Change { key: key.to_string(), kind: ChangeKind::Value, old: x, new: y });
        }
        if lx != ly {
            out.push(Change { key: key.to_string(), kind: ChangeKind::Lock, old: Some(Value::Bool(lx)), new: Some(Value::Bool(ly)) });
        }
    }
    let (sa, sb) = (old.standard.as_ref().map(|s| &s.values), new.standard.as_ref().map(|s| &s.values));
    let empty = Default::default();
    let (va, vb) = (sa.unwrap_or(&empty), sb.unwrap_or(&empty));
    for k in va.keys().chain(vb.keys()).collect::<std::collections::BTreeSet<_>>() {
        if find(k).is_none() && va.get(k) != vb.get(k) {
            out.push(Change { key: k.clone(), kind: ChangeKind::Value, old: va.get(k).cloned(), new: vb.get(k).cloned() });
        }
    }
    for k in old.standard.iter().chain(new.standard.iter()).flat_map(|s| s.locks.iter()).collect::<std::collections::BTreeSet<_>>() {
        if find(k).is_none() && old.locks(k) != new.locks(k) {
            out.push(Change { key: k.clone(), kind: ChangeKind::Lock, old: Some(Value::Bool(old.locks(k))), new: Some(Value::Bool(new.locks(k))) });
        }
    }
    out.extend(fields_without_setting(old, new));
    out
}

/// The fields of the two files that changed without any setting of the registry showing it.
fn fields_without_setting(old: &CompanyData, new: &CompanyData) -> Vec<Change> {
    let mut out = Vec::new();
    let skip = ["version", "log", "files", "values", "locks"];
    let fields = |v: Option<Value>| v.and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let std_of = |c: &CompanyData| fields(c.standard.as_ref().and_then(|s| serde_json::to_value(s).ok()));
    let prof_of = |c: &CompanyData| fields(c.profile.as_ref().and_then(|s| serde_json::to_value(s).ok()));
    let (sa, sb) = (std_of(old), std_of(new));
    let (pa, pb) = (prof_of(old), prof_of(new));
    let explained = |probe: CompanyData| !between_settings_only(old, &probe).is_empty();
    for k in sa.keys().chain(sb.keys()).collect::<std::collections::BTreeSet<_>>() {
        if skip.contains(&k.as_str()) || sa.get(k) == sb.get(k) {
            continue;
        }
        let mut probe = sa.clone();
        match sb.get(k) {
            Some(v) => drop(probe.insert(k.clone(), v.clone())),
            None => drop(probe.remove(k)),
        }
        let standard = serde_json::from_value::<Standard>(Value::Object(probe)).ok();
        if !explained(data(&old.dir, standard.as_ref(), old.profile.as_ref())) {
            out.push(Change { key: format!("standard.{k}"), kind: ChangeKind::Value, old: sa.get(k).cloned(), new: sb.get(k).cloned() });
        }
    }
    for k in pa.keys().chain(pb.keys()).collect::<std::collections::BTreeSet<_>>() {
        if k == "version" || pa.get(k) == pb.get(k) {
            continue;
        }
        let mut probe = pa.clone();
        match pb.get(k) {
            Some(v) => drop(probe.insert(k.clone(), v.clone())),
            None => drop(probe.remove(k)),
        }
        let profile = serde_json::from_value::<CompanyProfile>(Value::Object(probe)).ok();
        if !explained(data(&old.dir, old.standard.as_ref(), profile.as_ref())) {
            out.push(Change { key: format!("company.{k}"), kind: ChangeKind::Value, old: pa.get(k).cloned(), new: pb.get(k).cloned() });
        }
    }
    out
}

/// The changes of the registry's settings between two states, without the fields the registry does not show.
fn between_settings_only(old: &CompanyData, new: &CompanyData) -> Vec<Change> {
    let (a, b) = (Cx::over(old.clone()), Cx::over(new.clone()));
    ALL.iter()
        .filter(|d| d.has_scope(Scope::Company))
        .filter(|d| d.layer_json(Scope::Company, &a) != d.layer_json(Scope::Company, &b))
        .map(|d| Change { key: d.meta().key.into(), kind: ChangeKind::Value, old: None, new: None })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(f: impl FnOnce(&mut Standard, &mut CompanyProfile)) -> (CompanyData, CompanyData) {
        let dir = std::path::Path::new("x");
        let (mut s, mut p) = (Standard::default(), CompanyProfile::default());
        let before = data(dir, Some(&s), Some(&p));
        f(&mut s, &mut p);
        (before, data(dir, Some(&s), Some(&p)))
    }

    #[test]
    fn a_changed_value_and_a_lock_are_two_changes_with_the_key_of_the_setting() {
        let (a, b) = with(|s, p| {
            s.wire_width = 2.0;
            s.locks.insert("standard.wire_width".into());
            p.logo_size = 30.0;
        });
        let c = between(&a, &b);
        let find = |key: &str, kind: ChangeKind| c.iter().find(|c| c.key == key && c.kind == kind).unwrap_or_else(|| panic!("{key}: {c:?}"));
        assert_eq!((find("standard.wire_width", ChangeKind::Value).old.clone(), find("standard.wire_width", ChangeKind::Value).new.clone()), (Some(1.0.into()), Some(2.0.into())));
        assert_eq!(find("standard.wire_width", ChangeKind::Lock).new, Some(Value::Bool(true)));
        assert_eq!(find("company.logo_size", ChangeKind::Value).new, Some(30.0.into()));
        assert_eq!(c.len(), 3, "{c:?}");
    }

    #[test]
    fn fixing_a_value_nobody_set_is_a_lock_and_no_change_of_the_value() {
        let (a, b) = with(|s, _| {
            s.locks.insert("standard.wire_width".into());
        });
        let c = between(&a, &b);
        assert_eq!(c.iter().map(|c| (c.key.as_str(), c.kind)).collect::<Vec<_>>(), [("standard.wire_width", ChangeKind::Lock)]);
    }

    #[test]
    fn nothing_changed_gives_nothing() {
        let (a, b) = with(|_, _| {});
        assert!(between(&a, &b).is_empty());
    }
}
