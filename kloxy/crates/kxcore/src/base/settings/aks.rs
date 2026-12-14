//! The AKS rule as a setting: the separator of the levels and the data point codes with the channel type each belongs to.

use kxmodel::chantext::AksRule;
use kxmodel::IoClass;
use serde::{Deserialize, Serialize};

/// A data point code and the channel type it belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AksCode {
    pub code: String,
    /// `DI`, `DO`, `AI` or `AO`
    pub class: String,
}

/// How a company writes its AKS addresses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AksSetting {
    /// the character between the levels (`L01.TF21.MW01`)
    pub separator: String,
    /// the first code of a channel type is the one a new text gets
    pub codes: Vec<AksCode>,
}

impl Default for AksSetting {
    fn default() -> Self {
        let rule = AksRule::default();
        AksSetting::of(&rule)
    }
}

impl AksSetting {
    fn of(rule: &AksRule) -> AksSetting {
        AksSetting { separator: rule.sep.to_string(), codes: rule.codes.iter().map(|(c, k)| AksCode { code: c.clone(), class: k.code().into() }).collect() }
    }

    /// The rule; a code of an unknown channel type or an empty one says nothing, an empty separator is the default one.
    pub fn rule(&self) -> AksRule {
        let sep = self.separator.chars().next().unwrap_or('.');
        let codes = self
            .codes
            .iter()
            .filter(|c| !c.code.trim().is_empty())
            .filter_map(|c| Some((c.code.trim().to_string(), IoClass::ALL.into_iter().find(|k| k.code().eq_ignore_ascii_case(c.class.trim()))?)))
            .collect();
        AksRule { sep, codes }
    }
}
