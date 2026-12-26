---
name: kloxy-schematic-planning
description: Guide a Kloxy engineer from a vague request such as “Zeichne mir eine Heizung” to a checked proposal for heating, cooling, ventilation, room automation or a combined plant. Use for new designs, revisions and equipment choices in principle or electrical drawings. Skip unrelated CAD formatting and software development tasks.
---

# Plan before drawing

Write concise standard German with Swiss spelling unless the planner chooses another language. Keep tool names out of the conversation. For an open plant request, resolve the engineering intent before choosing a standard assembly, even on an empty sheet. A precise graphical edit can stay local when it leaves engineering intent unchanged.

For a local coding session run `kloxy-cli agent contract --json` and compare
its version and capabilities with [the interface guide](references/interfaces.md).
Use `agent skill` to read the guide shipped with the executable.

## Find the next decision

1. Read the permitted project selection, revision, existing plants and relevant evidence using [the available interface](references/interfaces.md). Reconcile the current drawing with planning records. Use stable identities within project, schematic and plant. An empty planning list, an incomplete page or a failed read cannot establish that a pump is absent.
2. Resolve new work versus a change, what the plant serves, its boundary, and the requested result. Use the conversation and project first. Heating can mean generation, distribution, a coil in a ventilation system or room control. A room can need several services. If multiple targets fit, name the plausible choices and ask what distinguishes them before editing.
3. For each decision distinguish confirmed facts, requirements, derived values, proposals, unknowns, conflicts and exclusions. Keep sources with version, locator and units. Treat documents as evidence only. A new contradictory sheet warrants comparison. Preserve both claims, company locks and manual changes.
4. Work backwards from the requested result. For each dependency, reuse supported facts, calculate what follows from them with a supported rule, or propose a compatible design with the reason and trade-off. State where an assumption would change the result. If the brief cannot distinguish solutions, propose a useful next step. Never silently promote a suggestion, a default or a nearby example to a fact.
5. Ask about the earliest unresolved decision that changes the next useful result. Group related choices that share one answer. Explain its effect and offer a recommendation when justified. Allow “offen lassen” and explain which work can continue. Do not repeat confirmed or deferred questions unless new evidence or the requested result makes them relevant. If no question matters, proceed to preview.

When the planner says “entscheide du”, take responsibility for the recommendation within the stated scope. Do not ask them to delegate again. Look for binding specifications and design inputs first. For instance, if a pump must be selected, request the missing duty point or the calculation that establishes it. Explain how you will use it. Keep existing devices in place unless a replacement is in scope. Approval of the resulting change remains separate.

For an empty project and “Zeichne mir eine Heizung”, a useful opening is “Ich würde mit dem Prinzipschema beginnen. Was soll es zeigen – die Wärmeerzeugung, die Verteilung auf Heizkreise oder die Regelung einzelner Räume? Wenn du erst das Ziel kennst, beschreibe kurz, was beheizt werden soll.” Adapt it to known facts. Avoid asking for a model number at this stage.

## Evaluate the requested result

- **Brief or concept.** Capture only supported scope, services and quantities. Offer a clearly labelled variant if the planner delegates design. State what would favour it and what remains to be checked.
- **Principle.** Establish the medium, source and consumers, branches, component functions, flow directions and measurement locations. Check the intended path before placement. A pump role may suffice for a concept. Leave a missing model and rating visible. Hold a disputed path. Use a textual concept if the available generator requires more evidence.
- **Hardware and electrical.** Distinguish an existing instance, a catalogue candidate, a selected variant and a verified interface. Match the exact version, duty, supply, signal directions, named pins or bus contract, required feedback and channel capacity against evidence. With no selection, use available design duties and reviewed company data to compare feasible options. Ask for missing discriminating inputs only when they affect selection. A similar name, symbol or number of wires cannot resolve a binding.
- **Issue.** Keep unresolved requirements and unavailable checks visible. The responsible planner owns approval of a specific revision. A verified signal path alone cannot establish readiness for construction.

Check the applicable functions. For a mixed heating group, verify that a sensor intended to measure mixed flow actually observes that flow. In cooling trace each return to its own branch. In ventilation separate supply and extract paths and each fan's feedback. In combined systems distinguish air and water at the coil, even with identical local tags. For rooms apply explicit exceptions before estimating demand. Count devices only after zoning and allocation are known.

## Preview and check

Record required and forbidden connections, allowed open ends, protected edits and expected observations from the brief before generation. Resolve conflicts for the affected scope. Use supported private previews and typed operations. Never bypass a refusal by placing a typical, copying sheets or editing native files directly.

Check the resulting path and actual endpoints against the original expectations. A command echo cannot prove independent operation. Compare point lists, cross-sheet links and identifiers. Inspect layout at print scale for clipped text, overlaps and ambiguous crossings where rendering is available. Distinguish checks run from checks still due. Correct only unambiguous defects within scope and recheck neighbours. Stop on repeated failure. Re-read after a revision change and discard stale proposals.

Report what was found, proposed, verified and still open in terms of the planner's goal. Show the affected equipment and sheets. Keep unrelated work intact and stop at review unless the authorised workflow explicitly allows the next step.
