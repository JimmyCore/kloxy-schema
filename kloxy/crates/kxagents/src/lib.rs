//! AI agents without a screen and without the workspace: the agents and their store, chat sessions and tasks with their
//! files, modes, cards and queue, the daily cost ledger, AI providers and voice settings. The core runs the agent loop
//! and the tools; this crate holds the state and rules that do not need the open document.

pub mod access;
pub mod agents;
pub mod answer;
pub mod assembly;
pub mod budget;
pub mod chat;
pub mod context;
pub mod corrections;
pub mod day;
pub mod effort;
pub mod eval;
pub mod evidence;
pub mod fit;
pub mod flow;
pub mod intent;
pub mod plan;
pub mod pointer;
pub mod query;
pub mod requests;
pub mod rights;
pub mod runtime;
pub mod scorecard;
pub mod tasks;
pub mod trials;
pub mod voice;
