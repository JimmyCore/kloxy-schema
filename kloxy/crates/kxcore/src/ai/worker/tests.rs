use super::*;
use kxsdk::api::tools::engineering::plant_contracts;
use std::cell::Cell;

#[derive(Default)]
struct Draft {
    writes: usize,
    deny_after: Option<usize>,
    checks: Cell<usize>,
    reads: Cell<usize>,
    protected: bool,
}

impl PrivateDraft for Draft {
    fn authorize(&self, _: &str, _: &str, _: Option<&PlantRef>) -> Result<EditScope<'_>, Failure> {
        let n = self.checks.get();
        self.checks.set(n + 1);
        if self.deny_after.is_some_and(|limit| n >= limit) {
            return Err(Failure::Denied);
        }
        Ok(EditScope { project: "school", revision: "r1", protected: self.protected })
    }
    fn source(&self, input: &str, version: &str) -> Result<Source, Failure> {
        if input != "heating" || version != "1" {
            return Err(Failure::Denied);
        }
        self.reads.set(self.reads.get() + 1);
        Ok(Source { input: input.into(), version: version.into(), confirmed: false })
    }
    fn ensure_plant(&mut self, request: EnsurePlant) -> Result<PlantRef, Failure> {
        assert!(!request.source.confirmed);
        self.writes += 1;
        Ok(PlantRef { project: "school".into(), revision: "r1".into(), plant: "p1".into() })
    }
    fn ensure_pump(&mut self, request: EnsurePump) -> Result<PumpRef, Failure> {
        assert!(!request.source.confirmed);
        assert!(matches!(request.power, Power::Unknown {}));
        self.writes += 1;
        Ok(PumpRef { group: request.group, pump: "u1".into() })
    }
}

#[test]
fn a_failed_second_edit_cannot_return_a_draft_even_when_caught() {
    let [plant, pump] = plant_contracts();
    let script = |input: &Value| format!(r#"kx["kx.plant.ensure"]({}); try {{ return kx["kx.plant.pump"]({input}); }} catch (_) {{ return true; }}"#, plant["example"]);
    let code = script(&pump["example"]);
    let run = |draft| preview(draft, 1, &code, Arc::default());
    let (draft, result) = run(Draft::default()).unwrap();
    assert_eq!(draft.writes, 2);
    assert_eq!(result.value["pump"], "u1");
    assert!(matches!(run(Draft { deny_after: Some(2), ..Default::default() }), Err(Failure::Denied)));
    assert!(matches!(run(Draft { protected: true, ..Default::default() }), Err(Failure::Contract(JobError::ProtectedEdit {}))));
    for (field, error) in [("project", JobError::WrongProject {}), ("revision", JobError::StaleRevision {})] {
        let mut bad = pump["example"].clone();
        bad["group"][field] = "foreign".into();
        assert_eq!(preview(Draft::default(), 1, &script(&bad), Arc::default()).err(), Some(Failure::Contract(error)));
    }
    assert!(matches!(preview(Draft::default(), 1, &code, Arc::new(AtomicBool::new(true))), Err(Failure::Cancelled)));
    assert!(preview(Draft::default(), 1, "return kx.run_command({});", Arc::default()).is_err());
}

#[test]
fn denied_or_stale_calls_do_not_resolve_sources() {
    let [plant, pump] = plant_contracts();
    let mut draft = Draft { deny_after: Some(0), ..Draft::default() };
    assert_eq!(call(&mut draft, EnsurePlant::ID, plant["example"].clone()), Err(Failure::Denied));
    draft.deny_after = None;
    let mut wrong = pump["example"].clone();
    wrong["group"]["revision"] = "expired".into();
    assert_eq!(call(&mut draft, EnsurePump::ID, wrong), Err(Failure::Contract(JobError::StaleRevision {})));
    assert_eq!((draft.reads.get(), draft.writes), (0, 0));
    call(&mut draft, EnsurePlant::ID, plant["example"].clone()).unwrap();
    assert_eq!((draft.reads.get(), draft.writes), (1, 1));
}

#[test]
fn structured_and_script_calls_share_a_transaction() {
    let [plant, pump] = plant_contracts();
    let calls = vec![(EnsurePlant::ID.to_owned(), plant["example"].clone()), (EnsurePump::ID.to_owned(), pump["example"].clone())];
    let code = format!(r#"kx["kx.plant.ensure"]({}); return kx["kx.plant.pump"]({});"#, calls[0].1, calls[1].1);
    let (direct, values) = preview_calls(Draft::default(), 1, calls.clone(), Arc::default()).unwrap();
    let (script, outcome) = preview(Draft::default(), 1, &code, Arc::default()).unwrap();
    assert_eq!(values[1], outcome.value);
    assert_eq!((direct.writes, direct.checks.get()), (script.writes, script.checks.get()));
    for n in 0..direct.checks.get() {
        let draft = || Draft { deny_after: Some(n), ..Default::default() };
        assert_eq!(preview_calls(draft(), 1, calls.clone(), Arc::default()).err(), Some(Failure::Denied));
        assert_eq!(preview(draft(), 1, &code, Arc::default()).err(), Some(Failure::Denied));
    }
    let stop = Arc::new(AtomicBool::new(false));
    let limits = kxscript::Limits { calls: 1, ..Default::default() };
    for cancel in [false, true] {
        let mut tx = Transaction::new(Draft::default(), 1, stop.clone(), &limits).unwrap();
        tx.dispatch(&calls[0].0, calls[0].1.clone()).unwrap();
        stop.store(cancel, Ordering::Release);
        assert!(tx.dispatch(&calls[1].0, calls[1].1.clone()).is_err());
        assert!(tx.draft.is_err());
        assert!(tx.finish().is_err());
    }
}
