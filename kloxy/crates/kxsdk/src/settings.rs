//! Host-facing project settings. Extensions can declare project fields and request an explicit proposal.
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub key: String,
    pub previous: Value,
    pub value: Value,
}

pub trait SettingsHost {
    type Definition: ?Sized + 'static;
    fn register(namespace: &str, definitions: &[&'static Self::Definition]) -> Result<(), String>;
    fn settings(&self, search: &str) -> Result<Vec<Value>, String>;
    fn propose_setting(&self, key: &str, value: Value) -> Result<Proposal, String>;
}
