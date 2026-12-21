//! AI in the core: the agent loop, running tools on the open workspace, the dispatcher, teams and the AI's view of
//! the project. Agents, tasks, modes, costs, providers and voice settings without the workspace are in `kxagents`.

pub mod access;
pub mod agents;
pub mod articles;
pub mod automation;
mod binding;
pub mod brief;
pub mod chat;
pub mod commands;
mod context;
pub mod day;
pub mod devtypes;
pub mod dispatch;
mod equipment;
pub mod flow;
pub mod lists;
mod project;
pub mod prompt;
mod proposal;
mod query;
mod readability;
pub(crate) mod register;
mod repair;
mod requirements;
mod rights;
pub mod runner;
pub mod script;
pub mod snapshot;
pub mod symbols;
pub mod tasks;
pub mod team;
mod toolcall;
pub(crate) mod toolmark;
mod tools;
pub mod typicals;
mod verification;
pub mod voice;
