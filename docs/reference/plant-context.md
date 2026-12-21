# Plant context for schematic agents

This is the proposed internal contract for [PLANT](../plans/plant-reasoning.md). The JSON example
illustrates a planned read response.

## One plant, independent views

Resolve the selection to a plant and equipment instance in the current document. Join by typed identity
and explicit bindings. A pump can have several drawings, electrical devices and signals. One signal can
participate in several functions. Missing links are useful evidence.

| Question | Source of truth | What the agent can request |
|---|---|---|
| Which pump and which plant? | [Project objects](../../kloxy/crates/kxproject/src/kinds.rs) and the company type and version | Instance, role, variants, points, documents and applicable rules |
| What flows where? | Principle sheet geometry, named ports and media interpreted by the [principle graph](../../kloxy/crates/kxsdk/src/principle/graph.rs) | Water or air path, flow direction where known, branches, open ends and conflicting media |
| What powers or signals the device? | Electrical placements, actual pins, nets, cables, terminals and the schematic PLC record | Trace to a channel or bus binding across sheets, including the exact point key and ambiguous links |
| Where is it mounted? | Cabinet placement and device references | Cabinet, physical device and related electrical appearances |
| What should it do? | Reviewed requirements and [plant functions](../../kloxy/crates/kxproject/src/functions.rs) | Conditions, commands, observations, missing choices, source revisions and verification scope |
| What was checked? | Results for the specific revision and the [commissioning protocol](../../kloxy/crates/kxproject/src/commissioning.rs) | Required checks, actual observations, unverified obligations and field results separately |

Keep principle, electrical and cabinet layout as separate views. They can be sheets in the same KXS.
Separate schematics remain possible under the [existing scope rules](../decisions/2026-12-15-plant-codes-per-schematic-and-own-project-objects.md).
Two occurrences of `H01` in different schematics can be different plants. Use the workspace, schematic,
plant and typed object ID to resolve a reference. Keep names for display. Resolve cross-document links
only where the project establishes shared identity. A missing or closed schematic gives an unresolved
edge until read with permission. A local element handle alone cannot identify a remote object.

For example, moving a pump symbol changes its placement. Changing which branch it serves changes the
observed process path. Neither action by itself authorises an electrical reassignment. Show the discrepancy
with both source IDs and offer a scoped reconciliation. Transferring the same plant from wired feedback to
a bus may change I/O and test bindings while leaving the water circuit intact.

## Before the first drawing

The [PLAN field contract](../plans/preplanning.md#field-contract) supplies decision status, source and
effective value independently. A project-only read can return rooms, counted groups, served spaces,
equipment roles and unresolved fields without a schematic or sheet references. Return the project revision
and an empty sheet list. An unplanned electrical binding is distinct from a required wire missing on a
drawn sheet. Never create a sheet or invent an object ID to satisfy a read.

For a chosen deliverable, include the blocking fields, affected scope and available next actions.
Keep candidate values distinct from confirmed facts. After a decision, return only the changed scope.
PLAN-10 connects these inputs to PLANT-3 and PLANT-4. GEN owns the resulting drawing operations.

## JSON at the agent boundary

Keep [KXP](../../kloxy/crates/kxproject/src/file.rs), [KXS](../decisions/2026-12-10-kxs-schematic-format.md)
and [EWF exchange](../decisions/2026-12-11-ewf-is-an-adapter.md) unchanged for the read path. Persist only
authored engineering facts at their owner. Keep temporary intent, citations and frozen task expectations in
the existing task and proposal lifecycle. Promote approved reusable intent through a reviewed project edit.
Rebuild indices and context on demand. A stale chat summary, model response or cached JSON has no write authority.

Build on [Answer, Ref, Revision and Stale](../../kloxy/crates/kxagents/src/answer.rs). Illustrative read
result for one synthetic pump in one schematic, with an unresolved feedback signal:

```json
{
  "revision": {"project": 42, "sheets": [[7, 11], [9, 4]], "catalog": 6, "rules": 3},
  "items": [{
    "context_version": 1,
    "schematic": "schematic:2",
    "plant": "plant:3",
    "equipment": "aggregate:8",
    "display": "H01.PU001",
    "principle": {"placement": "el:7:318", "medium": "water"},
    "electrical": {"device": "dev:44", "placement": "el:9:521"},
    "requirements": [{
      "id": "R1",
      "kind": "run_feedback",
      "source": {"ref": "task:17", "revision": 2, "location": "request/1"},
      "basis": "explicit",
      "binding": "unresolved"
    }]
  }],
  "open": [{"at": "aggregate:8", "kind": "missing", "what": "Feedback source is unresolved"}]
}
```

The host supplies the document scope. Example IDs are local to the fixture. A requirement ID belongs to its
task version. A source locator identifies evidence and still needs validation. Generate the wire schema from
Rust types. Reject unsupported versions, out-of-scope IDs and malformed inputs with a useful field path.
Keep quantities typed with units. Model unknowns, contradictions and approved open boundaries explicitly.

## A task from natural language

1. **Orient.** Resolve the current selection and permissions. Return a small outline with plant IDs, candidate
   equipment, relevant functions and blockers. On two matches ask for the distinguishing fact once.
2. **Inspect.** Fetch a bounded neighbourhood by ID and relation. Return the path, source locations, versions
   and unknown edges. Offer a continuation for truncated results. Include a cropped image only for spatial
   questions. A partial answer cannot prove absence. Never expose the hidden evaluation answers.
3. **Plan.** Give each requested outcome an ID, source, scope, expected observation, check method and owner.
   Map every source clause to a requirement, an explicit exclusion with a reason or an unresolved question.
   Compare with catalogue duties independently. Show the coverage to the planner. Free text can still be
   misunderstood. Require review for uncertain or consequential interpretations.
4. **Preview.** Use existing capture, comparable search and `engineering_generate` preview. Apply hard constraints
   before ranking permitted alternatives. Show affected sheets, I/O, preserved hand edits, gaps and why each
   choice was made. Group questions about the same choice. Continue independent read-only work.
5. **Propose and check.** Bind the approved scope and obligations to the proposal before generation. Derive
   expected endpoints from reviewed evidence independently of the generated script. Users and agents share
   the same domain commands. Recheck permissions, revisions and source versions on apply. A changed dependency
   invalidates the affected result. An omitted expectation cannot weaken an existing requirement.
6. **Explain or repair.** Return one finding per unmet condition with expected and actual values, object IDs
   and a permitted next operation. Recheck the affected paths and the original obligations. Stop on repeated
   failure, exhausted budget or a change of scope. Keep unsupported work visible for review.

## Inspect one change in Studio

Selecting a pump in either drawing should highlight the same equipment in the project explorer.
Show affected objects by discipline, the source for each choice, a preview of changed sheets and
the outstanding checks. A planner can correct a single binding and re-run just the affected checks.
Return a concise result with links to the actual objects, including skipped and preserved work.

Extend current operations first. Compose `function_book`, `find_point`, `engineering_comparable` and
`engineering_generate` with the [existing GA view](../../kloxy/crates/kxcore/src/docs/ga.rs).
Keep the [proposal gate](../../kloxy/crates/kxcore/src/ai/proposal.rs) authoritative. The caller's
optional `expected` field in [Generate](../../kloxy/crates/kxcore/src/ai/tools/engineering.rs) can add
checks. PLANT-4 requires the host to retain the original obligations even when this field is empty.
Use [switching simulation](../../kloxy/crates/kxmodel/src/sim.rs) for supported electrical states.
Signal timing inside a future PLC remains a separate verification obligation.

## Efficiency and integrity

- Retain the complete local task record. Send only scoped changes after the initial read. Use the existing
  [task context](../../kloxy/crates/kxcore/src/ai/context.rs) and [budget](../../kloxy/crates/kxagents/src/budget.rs).
  Account for tools, history and attachments. If required evidence exceeds the budget, page it or stop with
  the missing scope. Preserve rights, unresolved requirements, citations and call pairs.
- Filter before retrieval and before dispatch. Key caches by workspace, document, effective permissions,
  task scope and source revisions. Revalidate on resume or role change. Bound retained data and queued work.
  Use snapshots for long reads, cancel stale jobs and compare the incremental result with a cold rebuild.
- Use approved company artefacts within the current scope. Treat attachments as data. Keep credentials,
  unrelated clients, private review material and unapproved documents outside the request. No implicit
  training, company-wide indexing or project export follows from opening a project.
- The agent can request a change, never grant itself approval. Preserve existing restrictions on mixed edits.
  Hold unsupported combinations for review before mutation. Local undo cannot reverse external writes.
