---
title: Changes of the AI to the project file live in its proposal and are undone with the schematic's
status: accepted
---

## Context

The AI proposal holds one `Delta` per tool for the schematic. The project file (`.kxp`) holds parties, plants,
attribute values and offers that an agent can change as well. If those changes were written at once and outside the
proposal, discarding the proposal would leave them behind, and accepting would give no undo step for them.

## Decision

- The agent's tools for the project (`read_project`, `add_party`, `set_plant`, `set_attribute_value`,
  `create_offer`) run through the same project operations as the user's windows, inside the proposal
  (`ProposalSlot::project`). The project file is saved at once; the deltas are kept with the proposal.
- Discarding applies them in reverse (`merge_project`), accepting records them in the undo step of the proposal.
- On a kloxy schematic the undo step holds the project deltas too (`KloxySteps::project`), as an EWF step does.
- Sending and deciding offers and creating orders stay with the user: no tool exists for them.

## Consequences

- One test covers read, change, discard, accept, undo and redo on the sample project.
- A new project operation for the agent must run through `project_change` so that it lands in the proposal.
