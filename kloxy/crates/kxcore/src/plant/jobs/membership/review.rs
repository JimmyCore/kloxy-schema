//! Compare the staged project and drawing after a cold reopen, outside the script.
use super::{super::starter::examples::Family, ProjectDraft};
use serde_json::{json, Value};
use std::path::Path;

impl ProjectDraft {
    fn drawing_review(&self, stage: &Path, family: Family) -> Result<Value, String> {
        let filename = self.file.file_name().ok_or("Projektdatei fehlt.")?;
        let cold = Self::open(&stage.join(filename))?;
        if cold.project() != self.project() {
            return Err("Prüfkopie weicht vom Entwurf ab.".into());
        }
        let mut members = cold.project().objects().schematics.iter();
        let (_, member) = members.next().ok_or("Schema fehlt.")?;
        if members.next().is_some() {
            return Err("Schema nicht eindeutig.".into());
        }
        let origin = member.assembly.as_ref().ok_or("Zeichenauftrag fehlt.")?;
        let kind = match family {
            Family::Heating => "h01",
            Family::Ventilation => "l01",
            Family::Cooling => "k01",
            Family::Rooms => "r01",
            Family::Combined => "combined",
        };
        let layout = match origin.groups.first().map(|g| g.principle) {
            Some(101) => "ch",
            Some(501) => "compact",
            _ => return Err("Blattprofil nicht prüfbar.".into()),
        };
        let preset = format!("{kind}-{layout}");
        let report = cold.verify_engineering(&cold.revision(), &preset)?;
        let checks = report["checks"].as_array().filter(|v| !v.is_empty()).ok_or("Prüfbefunde fehlen.")?;
        let mut pending = vec![];
        let mut faults = vec![];
        let mut observed = vec![];
        for row in checks {
            let field = row["field"].as_str().ok_or("Prüffeld fehlt.")?;
            let check = json!({"object":row["object"],"field":field,"rule":row["rule"],"status":row["status"]});
            if row["status"] == "verified" {
                observed.push(check);
            } else if row["status"] == "unverified" && matches!(field, "article.variant" | "function.evidence" | "normative.clause") {
                pending.push(check);
            } else {
                faults.push(json!({"check":check,"expected":row["expected"],"observed":row["observed"]}));
            }
        }
        for field in ["print.warnings", "physical.paths", "handover.points"] {
            if !checks.iter().any(|c| c["field"] == field) {
                return Err("Pflichtprüfung fehlt.".into());
            }
        }
        let groups = origin.groups.iter().map(|g| json!({"plant":g.plant,"principle":g.principle,"electrical":g.field,"points":g.points})).collect::<Vec<_>>();
        Ok(json!({"preset":preset,"groups":groups,"list":"datenpunkte","observed":observed,"pending":pending,"faults":faults,
            "status":if faults.is_empty() {"partial"} else {"blocked"},"engineeringRelease":false}))
    }

    pub(super) fn review_copy(&self, family: Family, allowed: impl Fn() -> bool) -> Result<Value, String> {
        kxadapter::native::stage_import(&std::env::temp_dir().join("review"), false, |stage| {
            let mut result = None;
            self.publish_to(&stage.join("draft"), false, allowed, |dir| {
                result = Some(self.drawing_review(dir, family)?);
                Ok(())
            })?;
            result.ok_or_else(|| "Prüfung fehlt.".into())
        })
    }

    pub(super) fn publish_reviewed(&self, target: &Path, history: bool, allowed: impl Fn() -> bool, review: Option<(Family, &Value)>) -> Result<std::path::PathBuf, String> {
        self.publish_to(target, history, allowed, |stage| {
            if let Some((family, previous)) = review {
                if previous["status"] != "partial" || self.drawing_review(stage, family)? != *previous {
                    return Err("Zeichnung gesperrt oder Prüfstand geändert.".into());
                }
            }
            Ok(())
        })
    }
}
