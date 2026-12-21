# Kloxy Studio product vision

For current schematic work, use the [schematic blueprint](architecture.md) and the
[H01 acceptance scenario](schematic-integration.md). This page describes future capabilities.

An engineer should be able to take a plant from requirements to commissioning in one project. Select a pump
in the project explorer, follow its feedback signal from a terminal to a control function and an operator screen,
then run the test that proves what happens when feedback is lost.

This is the target described by the [product decision](../decisions/2026-12-18-kloxy-studio.md) and the
[module decision](../decisions/2026-12-18-studio-module-boundaries.md). [Finishing the schematic editor](../decisions/2026-12-18-schematics-first.md)
takes priority over expanding Studio.

## One plant, several ways to work

The [PLANT plan](../plans/plant-reasoning.md) starts with schematic evidence and a
[scoped JSON view](plant-context.md) for the agent. The explorer starts with plants and equipment.
Switching between a diagram, code, HMI preview and test keeps
the selection. Project-wide views let a specialist review every I/O assignment or every alarm together.
An agent can work on the same selection, explain its evidence and show unresolved choices.

Each reusable equipment type ties together versioned parts through named roles. A pump can contribute a drawing
template, point definitions, a control function, a web component and test cases. An engineer can start with the
drawing alone. Adding another part reuses the existing pump identity. Studio reports gaps in coverage.

| Fact | Owner | How other modules use it |
|---|---|---|
| Plant, equipment instance, project data point | Project model in `kxproject` | Refer to the object by identity and resolve its current label for display |
| Channel assigned to a point | PLC project in the schematic | Resolve the [point key](../decisions/2026-12-15-project-articles-and-data-points-in-the-project-file.md) and check the binding after a rename |
| Device placement and wiring | Schematic model | Follow links to the equipment and terminals |
| Operating modes, interlocks and alarms | [Plant functions](../../kloxy/crates/kxproject/src/functions.rs) hold descriptions and point references. PLANT proposes explicit behaviour and timing. | Reuse these definitions for documentation and tests, then for future control and HMI generation. |
| Screen layout and presentation | HMI module | Bind controls to typed points and operations with explicit read or write access |

Keep authored extensions separate from generated output. Record the source object, revision and template version
for generated parts. Regeneration preserves manual work and flags conflicting changes for review.

## Developing a module independently

1. Define the inputs, outputs, owned facts, errors and required permissions for one use case. Give it a small
   fixture that runs without a window, a connected controller or an AI provider.
2. Put shared types and interfaces in the lowest appropriate domain layer. Keep the implementation behind the
   interface. Register new crates in [the layer check](../../kloxy/xtask/src/layers.rs). The core coordinates
   work across features. A renderer, for example, never calls a PLC generator.
3. Expose the operation through the internal command registry. Give editors and authorised agent tools the
   same validation, diagnostics and undo behaviour. The agent can compose operations into one reviewable change.
4. Test the implementation in isolation, then exercise its contract and one real Studio workflow. When a
   contract changes, update its consumers and fixtures together. Check saved project compatibility separately.

### Polymorphism at a real boundary

Today `kxadapter::Adapter` separates a format from its callers. A future controller target could use the same
pattern. The following Rust sketch illustrates the boundary.

```rust
trait ControlTarget {
    fn capabilities(&self) -> Capabilities;
    fn generate(&self, input: &ControlSnapshot) -> Result<Artifacts, Vec<Finding>>;
}
```

The core selects the implementation once per job. The input contains only the required functions, point bindings
and target settings for one revision. The output includes a map from generated elements back to project objects.
Run the same contract tests against a test double and each vendor adapter. Check that a missing binding or
unsupported function produces a finding tied to its source. Verify target-specific output with the target tools.
Generating an artifact confers no permission to deploy it.

## Keeping Studio responsive and safe

| Situation | Required behaviour | Verification |
|---|---|---|
| One point changes | Invalidate affected views and dependencies by ID. Batch updates across the UI boundary. | Trace which objects were rebuilt and measure input latency against the [schematic budgets](../plans/tempo.md) while a job runs. |
| Generation or simulation runs during editing | Process immutable inputs off the core thread. Bound concurrency and allow cancellation. | Change an input before completion. Discard or recompute the stale result and preserve the edit. |
| A proposal spans modules | Validate all affected edits before applying them as one undoable project change. | Inject a failure in the last module. Check for partial edits and verify that unrelated user changes survive discard and undo. |
| An agent, script or imported project asks for access | Enforce permitted operations and data scope in the host. Keep credentials outside model inputs. Isolate untrusted execution with resource and access limits. | Deny an unauthorised read, network call or write before any side effect. |
| A user moves from preview to a live system | Separate simulation, live observation and live writes. Require explicit authorisation for the selected target and revision. Record the action and result. | Confirm that preview cannot reach live outputs and that a changed target invalidates approval. Project undo only covers local edits. |

## After schematic acceptance

Keep this sequence outside current schematic implementation. The planner states the desired behaviour in
ordinary language. Present a reviewable set of typed functions, conflicting sources and uncovered clauses
before generating software. Keep the [text-only workflow](../decisions/2026-12-11-function-descriptions-without-function-model.md)
available. Unresolved prose remains documentation.

| Future step | Deliverable | Evidence to progress |
|---|---|---|
| 1. Executable control behaviour | A versioned, target-independent description of inputs, units, command and feedback roles, operating modes, transitions, priorities, timers and reset behaviour | With a virtual clock, test normal feedback, late or missing feedback, invalid input, mode changes and restart against independent expected traces. Each requirement has a test or an explicit gap. |
| 2. Controller target | Map a supported subset to a single real target behind `ControlTarget`. A Structured Text prototype for CODESYS and a Saia PG5/Fupla feasibility study are candidates. | Pin toolchain and library versions. Prove import, compilation and observable behaviour on the selected target. Report unsupported semantics and preserve hand-written extensions. No promise of vendor project round trips. |
| 3. Web HMI | Extend the [GA bindings](../../kloxy/crates/kxcore/src/docs/ga.rs) into typed read models and permitted commands. Generate equipment views, units, alarms and feedback indications. Keep the screen layout editable. | Run the same traces against the HMI. Show invalid or stale data explicitly. Reject unauthorised commands at the service. An HMI request never substitutes for observed feedback. |
| 4. Integrated verification | Pair controller, process simulation, HMI and commissioning evidence by revision. Keep simulated signals separate from live connections. | Replay faults, compare actual traces with the original requirements, test rollback of local edits and require separate approval for deployment and field acceptance. |

A controller adapter owns target-specific scheduling, data representations, library mappings and build
diagnostics. A graphical editor can display the reviewed logic when its semantics are representable.
Keep process calculations, protection requirements and physical field checks explicitly scoped.
A successful simulation alone cannot establish installation safety.

## First end-to-end example

Extend the [H01 schematic scenario](schematic-integration.md) once the editor is complete. Ask the agent to add pump run feedback and
report a fault if it remains absent after the configured delay. Use an agreed test case as the acceptance criterion.

1. Resolve the pump, feedback point and channel. If the delay or signal is unknown, show the unresolved input.
2. Preview the change across the schematic, I/O list, function description, controller logic and web HMI.
   Show which parts have been checked, which need review and which the current target cannot generate.
3. Simulate timely and missing feedback. Check the alarm timing and HMI against the expected behaviour. Repeat
   the request and verify that no duplicate point, binding or alarm appears.
4. Change just the delay. The logic, description and relevant tests follow. Wiring, screen layout and unrelated
   equipment stay unchanged. Verify the released application on the actual target during commissioning.

On a representative repeat project, test the hypotheses of **30 minutes for the schematic** and **one working
day for control software**. Record project size, reusable parts, review time, corrections and commissioning
defects alongside elapsed time from requirements to acceptance. These are targets to validate.
