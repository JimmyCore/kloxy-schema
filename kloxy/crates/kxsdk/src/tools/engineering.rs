//! Internal job contracts. Declaring an operation grants no permission to execute it.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub input: String,
    pub version: String,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlantRef {
    pub project: String,
    pub revision: String,
    pub plant: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PumpRef {
    pub group: PlantRef,
    pub pump: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PlantType {
    MixedHeating,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EnsurePlant {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: PlantType,
    pub source: Source,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub enum PowerUnit {
    W,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
pub enum Power {
    Unknown {},
    Known {
        #[schemars(range(min = 1))]
        value: std::num::NonZeroU32,
        unit: PowerUnit,
    },
    Excluded {
        reason: String,
    },
    Conflicting {
        sources: [Source; 2],
    },
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Connection {
    Wired,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EnsurePump {
    pub group: PlantRef,
    pub key: String,
    pub connection: Connection,
    pub power: Power,
    pub source: Source,
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "code", rename_all = "camelCase", deny_unknown_fields)]
pub enum JobError {
    InvalidInput {},
    IncompatibleVersion {},
    WrongProject {},
    StaleRevision {},
    ProtectedEdit {},
}

/// Values come from the selected job and host protection policy.
pub struct EditScope<'a> {
    pub project: &'a str,
    pub revision: &'a str,
    pub protected: bool,
}

impl EditScope<'_> {
    pub fn check(&self, target: &PlantRef) -> Result<(), JobError> {
        if target.project != self.project {
            return Err(JobError::WrongProject {});
        }
        if target.revision != self.revision {
            return Err(JobError::StaleRevision {});
        }
        if self.protected {
            return Err(JobError::ProtectedEdit {});
        }
        Ok(())
    }
}

pub trait Operation: Serialize + serde::de::DeserializeOwned + JsonSchema {
    type Output: Serialize + serde::de::DeserializeOwned + JsonSchema;
    const ID: &'static str;
    const VERSION: u32 = 1;
    const UNITS: &'static [&'static str];
    fn validate(&self) -> bool;

    fn decode(version: u32, input: Value) -> Result<Self, JobError> {
        if version != Self::VERSION {
            return Err(JobError::IncompatibleVersion {});
        }
        serde_json::from_value::<Self>(input).ok().filter(Self::validate).ok_or(JobError::InvalidInput {})
    }
}

const MAX_TEXT: usize = 128;

fn valid(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= MAX_TEXT && !text.contains(char::is_control)
}

impl Source {
    fn valid(&self) -> bool {
        valid(&self.input) && valid(&self.version)
    }
}

impl Operation for EnsurePlant {
    type Output = PlantRef;
    const ID: &'static str = "kx.plant.ensure";
    const UNITS: &'static [&'static str] = &[];

    fn validate(&self) -> bool {
        valid(&self.key) && valid(&self.label) && self.source.valid()
    }
}

impl Operation for EnsurePump {
    type Output = PumpRef;
    const ID: &'static str = "kx.plant.pump";
    const UNITS: &'static [&'static str] = &["W"];

    fn validate(&self) -> bool {
        valid(&self.key)
            && self.source.valid()
            && valid(&self.group.project)
            && valid(&self.group.revision)
            && valid(&self.group.plant)
            && match &self.power {
                Power::Excluded { reason } => valid(reason),
                Power::Conflicting { sources: [a, b] } => a.valid() && b.valid() && (a.input != b.input || a.version != b.version),
                _ => true,
            }
    }
}

fn describe<T: Operation>(example: T) -> Value {
    json!({
        "id":T::ID, "version":T::VERSION, "units":T::UNITS,
        "scope":"project", "mode":"draft", "effect":"plantWrite", "callers": ["internal"],
        "formats":["KXP"], "dependencies":["project","inputs"], "limits":{"maxTextChars":MAX_TEXT},
        "input":schemars::schema_for!(T), "result":schemars::schema_for!(T::Output),
        "error":schemars::schema_for!(JobError), "example":example
    })
}

pub fn plant_contracts() -> [Value; 2] {
    let source = Source { input: "heating".into(), version: "1".into(), confirmed: true };
    [
        describe(EnsurePlant { key: "heating/main".into(), label: "H01".into(), kind: PlantType::MixedHeating, source: source.clone() }),
        describe(EnsurePump {
            group: PlantRef { project: "school".into(), revision: "r1".into(), plant: "p1".into() },
            key: "circulation".into(),
            connection: Connection::Wired,
            power: Power::Unknown {},
            source,
        }),
    ]
}

#[cfg(test)]
mod tests;
