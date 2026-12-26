//! Read-only discovery and planning for an external coding agent.
use super::{json, project, read_json, Response, Value};
use sha2::{Digest, Sha256};

const GUIDE: &str = include_str!("../../../../docs/guides/kloxy-schematic-planning/SKILL.md");
const INTERFACES: &str = include_str!("../../../../docs/guides/kloxy-schematic-planning/references/interfaces.md");

pub(super) fn digest(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub(super) fn contract() -> Value {
    json!({"version":1,"capabilities":["advice","drawingReview"],"types":"native types","skill":"agent skill",
        "skillDigest":digest(format!("{GUIDE}\n{INTERFACES}")),"typesDigest":digest(kxcore::ai::worker::native::TYPES),
        "example":{"version":1,"capability":"advice","brief":"Zeichne mir eine Heizung","request":{"targets":["principle"]}},
        "refusal":{"input":{"version":1,"capability":"issue","brief":"Freigeben","request":{"targets":["workshop"]}},"code":"unsupportedCapability"},"engineeringRelease":false})
}

pub(super) fn skill() -> Value {
    json!({"version":1,"guide":GUIDE,"interfaces":INTERFACES})
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    version: u32,
    capability: String,
    brief: String,
    request: Value,
}

pub(super) fn plan(file: &str, base: &str, input: impl std::io::Read) -> Response {
    let plan: Plan = read_json(input)?;
    if plan.version != 1 {
        return Err((2, "incompatibleVersion"));
    }
    if plan.capability != "advice" {
        return Err((2, "unsupportedCapability"));
    }
    if plan.brief.trim().is_empty() || plan.brief.len() > 4096 {
        return Err((2, "invalidBrief"));
    }
    let batch = json!({"version":1,"operations":[{"op":"advice","request":plan.request}]});
    let view = project::native("batch", file, base, None, false, None, batch.to_string().as_bytes())?;
    let advice = &view["value"];
    let question = if advice["next"]["kind"] == "scope" && advice["next"]["evidence"]["scope"] == "noPlan" && plan.brief.to_lowercase().contains("heiz") {
        json!("Was soll die Heizung versorgen? Geht es um Wärmeerzeugung, Heizkreise oder Raumregelung?")
    } else {
        advice["next"]["action"].clone()
    };
    Ok(json!({"version":1,"revision":base,"briefDigest":digest(plan.brief),"decision":advice,"question":question,
        "published":false,"engineeringRelease":false}))
}
