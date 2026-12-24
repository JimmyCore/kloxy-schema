//! Versioned argument contracts for the job commands. Discovery never opens a project.
use super::{json, Response, Value};

struct Job {
    id: &'static str,
    usage: &'static str,
    example: Value,
}

fn jobs() -> Vec<Job> {
    let mut jobs = Vec::new();
    macro_rules! job {
        ($name:literal,$usage:literal,$example:tt) => {
            jobs.push(Job { id: concat!("kx.job.", $name), usage: $usage, example: json!($example) });
        };
    }
    job!("init","init <job> --profile Kloxy-CH",{"job":"Schule Zürich","profile":"Kloxy-CH"});
    job!("open","open <project>",{"project":"Schule Zürich/Project.kxp"});
    job!("copy","copy <project> --job <job>",{"project":"Schule Zürich/Project.kxp","job":"Kopie"});
    job!("inspect","inspect --job <job> --scope project",{"job":"Schule Zürich"});
    job!("trace","query --job <job> --scope project --revision <revision>",{"job":"Schule Zürich","revision":"r1","key":"H01.PU001"});
    job!("explain","query --job <job> --scope project --revision <revision>",{"job":"Schule Zürich","revision":"r1","key":"H01"});
    job!("check","check --manifest <manifest>",{"manifest":"job.json"});
    job!("preview","run --manifest <manifest> --preview",{"manifest":"job.json"});
    job!("run","run --manifest <manifest> --draft --expect <previewId>",{"manifest":"job.json","previewId":"reviewed-token"});
    job!("test","test --job <job> --revision <revision>",{"job":"Schule Zürich","revision":"r1"});
    job!("validate","validate --job <job>",{"job":"Schule Zürich"});
    job!("render","render --job <job> --revision <revision> --page <page>",{"job":"Schule Zürich","revision":"r1","page":101});
    job!("review","review --job <job> --revision <revision> --page <page> --expect <sha256>",{"job":"Schule Zürich","revision":"r1","page":101,"sha256":"0".repeat(64)});
    job!("diff","diff --job <job> --revision <revision> --against <against> --base <base>",{"job":"Schule Zürich","revision":"r2","against":"Archiv","base":"r1"});
    job!("resume","resume --job <job> --revision <revision>",{"job":"Schule Zürich","revision":"r1"});
    job!("discard","run --manifest <manifest> --review",{"manifest":"job.json","action":"discard"});
    job!("restore","restore --job <job> --revision <revision> --copy <copy>",{"job":"Schule Zürich","revision":"r1","copy":"Wiederhergestellt"});
    jobs
}

pub(super) fn ids() -> Vec<&'static str> {
    jobs().into_iter().map(|j| j.id).collect()
}

fn schema(job: &Job) -> Value {
    let mut properties = serde_json::Map::new();
    for (key, example) in job.example.as_object().unwrap() {
        let constraint = match key.as_str() {
            "page" => json!({"type":"integer","minimum":1,"maximum":i64::MAX}),
            "profile" | "action" => json!({"type":"string","const":example}),
            _ => json!({"type":"string","pattern":"\\S"}),
        };
        properties.insert(key.clone(), constraint);
    }
    let required: Vec<_> = properties.keys().collect();
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
}

pub(super) fn describe(id: &str) -> Response {
    let job = jobs().into_iter().find(|j| j.id == id).ok_or((2, "unknownOperation"))?;
    let stdin = match id {
        "kx.job.trace" | "kx.job.explain" => json!({"op":id.strip_prefix("kx.job.").unwrap(),"key":job.example["key"]}),
        "kx.job.discard" => json!({"action":"discard"}),
        "kx.job.init" => json!({"version":1,"profile":"<standard object>","brief":"<brief object>"}),
        "kx.job.test" => json!({"version":1,"assertions":[{"pointer":"/items/0","equals":"H01"}]}),
        _ => Value::Null,
    };
    Ok(json!({"id":id,"version":1,"usage":job.usage,"input":schema(&job),"example":job.example,"stdin":stdin}))
}

pub(super) fn validate(id: &str, args: &Value) -> Result<(), (u8, &'static str)> {
    let description = describe(id)?;
    let props = description["input"]["properties"].as_object().unwrap();
    if args.as_object().is_none_or(|obj| obj.len() != props.len())
        || !props.iter().all(|(key, rule)| {
            let value = &args[key];
            if rule["type"] == "integer" {
                return value.as_i64().is_some_and(|n| n > 0);
            }
            value.as_str().is_some_and(|v| !v.trim().is_empty() && !v.contains('\0')) && rule.get("const").is_none_or(|c| c == value)
        })
    {
        return Err((2, "invalidInput"));
    }
    Ok(())
}
