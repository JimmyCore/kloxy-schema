//! The AI proposal as the document sees it. The proposal lies next to the user's work: drawing and undo go on,
//! saving and project-wide work of the user wait until it is accepted or discarded. An AI command runs inside the
//! proposal and is not held up by it.

use kxsdk::tools::Proposal;

/// What the user sees when project-wide work waits for an open proposal.
pub const PROPOSAL_OPEN: &str = "Erst den Vorschlag der KI übernehmen oder verwerfen.";

#[derive(Default)]
pub struct ProposalSlot {
    /// open proposal of an agent (at most one)
    pub current: Option<Proposal>,
    /// an AI command runs (`ai_in_proposal`): it works in the open proposal instead of being held up
    pub(crate) ai_command: bool,
    /// the changes of the project file the AI made in the proposal: discarding takes them back, accepting keeps them
    /// in the step of the proposal
    pub(crate) project: Vec<kxproject::Delta>,
    /// whether the document had unsaved changes and its last undo step when the proposal began (a kloxy project): a
    /// discarded proposal leaves them as they were, if the user did nothing since
    pub(crate) started_unsaved: bool,
    pub(crate) started_at: u64,
    /// the devices whose tag the AI typed in the proposal: discarding gives them back to the path rule
    pub(crate) fixed: Vec<kxmodel::DeviceId>,
}

impl ProposalSlot {
    /// An AI proposal is open.
    pub fn is_open(&self) -> bool {
        self.current.is_some()
    }

    /// Project-wide work of the user waits: a proposal is open and no AI command runs inside it.
    pub fn project_work_waits(&self) -> bool {
        self.is_open() && !self.ai_command
    }

    /// `Err` with the message for the user while a proposal is open.
    pub fn guard(&self) -> Result<(), String> {
        if self.is_open() {
            return Err(PROPOSAL_OPEN.into());
        }
        Ok(())
    }

    /// Like [`guard`](Self::guard), but an AI command inside the proposal may go on.
    pub fn project_guard(&self) -> Result<(), String> {
        if self.project_work_waits() {
            return Err(PROPOSAL_OPEN.into());
        }
        Ok(())
    }
}
