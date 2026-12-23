//! Evaluate user expectations against one reopened draft snapshot.
use crate::{read_json, sample, Response};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Read;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    version: u32,
    assertions: Vec<Expectation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expectation {
    pointer: String,
    equals: Value,
}

pub(super) fn run(path: &str, revision: &str, input: impl Read) -> Response {
    let suite: Suite = read_json(input)?;
    if suite.version != 1 {
        return Err((2, "incompatibleVersion"));
    }
    if !(1..=128).contains(&suite.assertions.len())
        || suite.assertions.iter().any(|a| !a.pointer.starts_with('/') || a.pointer.len() > 512 || a.pointer.split('~').skip(1).any(|rest| !rest.starts_with(['0', '1'])))
    {
        return Err((2, "invalidAssertions"));
    }
    let view = sample::resume(path, revision)?;
    let mut passed = true;
    let mut results = Vec::new();
    for assertion in suite.assertions {
        let actual = view.pointer(&assertion.pointer);
        let matched = actual == Some(&assertion.equals);
        passed &= matched;
        results.push(json!({"pointer":assertion.pointer,"found":actual.is_some(),"passed":matched}));
    }
    let status = if passed { "completed" } else { "blocked" };
    Ok(json!({"version":1,"operation":"test","revision":revision,"scope":"userAssertions",
        "status":status,"verdict":"incomplete","engineeringRelease":false,"results":results}))
}
