use super::*;
use kxsdk::api::tools::engineering::plant_contracts;
use std::cell::Cell;

#[derive(Default)]
struct Draft {
    writes: usize,
    deny_after: Option<usize>,
    checks: Cell<usize>,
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
