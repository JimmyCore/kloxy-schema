//! What the agent management shows: rows, provider choice and limits.

use super::*;

/// Longest allowed names and instructions.
pub const MAX_NAME: usize = 40;
pub const MAX_PROMPT: usize = 8000;
/// Effort levels the providers know (empty = the model's default).
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// Distinct levels the installed adapter can transmit. Compatible servers receive no effort field.
pub fn provider_efforts(kind: kxai::ProviderKind) -> &'static [&'static str] {
    match kind {
        kxai::ProviderKind::Anthropic => &EFFORTS,
        kxai::ProviderKind::OpenAi => &["low", "medium", "high"],
        kxai::ProviderKind::OpenAiCompatible => &[],
    }
}

/// The ids of the bundled agents.
pub const STANDARD_IDS: std::ops::RangeInclusive<u64> = 1..=7;

/// An agent in the management: its settings and what the UI needs to show with it.
#[derive(Serialize, Clone, Debug)]
pub struct AgentRow {
    pub agent: Agent,
    /// "provider / model" or the reason why there is none
    pub model: String,
    /// error text when the agent cannot start (no key, provider off)
    pub problem: Option<String>,
    /// "bereit", "arbeitet", "wartet", "fertig" (the most active state of its sessions)
    pub status: &'static str,
    pub sessions: usize,
    /// selectable in the open project (global or a project agent of this project)
    pub usable: bool,
    /// bundled agent (can be brought back with "Standardagenten wiederherstellen")
    pub standard: bool,
    /// reason why it cannot be deleted now
    pub keep: Option<String>,
}

/// A provider for the model choice.
#[derive(Serialize, Clone, Debug)]
pub struct ProviderChoice {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub efforts: &'static [&'static str],
    /// models for the fixed choice
    pub models: Vec<String>,
    /// models of the classes [fast, balanced, strong]
    pub tiers: [String; 3],
}

#[derive(Serialize, Clone, Debug)]
pub struct AgentsOverview {
    pub agents: Vec<AgentRow>,
    pub providers: Vec<ProviderChoice>,
    pub default_provider: String,
    /// key (path) of the open project; project agents can only be created for it
    pub project: Option<String>,
    pub project_title: String,
    /// file the agents are in (empty = not saved)
    pub file: String,
}

pub fn status_rank(s: Status) -> u8 {
    match s {
        Status::Running => 3,
        Status::Waiting => 2,
        Status::Done | Status::Interrupted => 1,
        Status::Ready => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxai::ProviderKind;

    #[test]
    fn adapters_offer_only_distinct_effort_levels() {
        assert_eq!(provider_efforts(ProviderKind::Anthropic), EFFORTS);
        assert_eq!(provider_efforts(ProviderKind::OpenAi), ["low", "medium", "high"]);
        assert!(provider_efforts(ProviderKind::OpenAiCompatible).is_empty());
    }
}
