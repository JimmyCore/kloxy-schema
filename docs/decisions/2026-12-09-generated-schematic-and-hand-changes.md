---
title: How a generated schematic treats hand changes
status: open
---

## Context

When the schematic is generated from the engineering model, the planner will still change things by hand: move a
terminal, add a note, swap a contactor for one the customer wants. The next change in the model (one more sensor, more
power) must not destroy that work, and the planner must not be afraid to regenerate.

## Options

- **Generate once, then by hand:** the generator only creates new sheets; later changes are drawn by hand. Simple, but
  model and schematic drift apart after the first change, and the model stops being the source.
- **Generated parts are locked:** generated objects cannot be edited, only the model can; hand work goes on separate
  sheets or areas. Safe and clear, but too rigid for real projects with customer wishes.
- **Overwrite on regeneration:** the generator owns its sheets and rewrites them; hand changes must be made in the
  model or a typical. Common in configurator tools, and the reason planners stop using them.
- **Three-way comparison by origin:** every generated object stores its origin (model object, typical, version) and
  the generator remembers what it last produced. On regeneration, the new result is compared with the last generated
  and the current state: what only the generator changed is updated, what only the planner changed stays, what both
  changed stays as it is and is reported; deleted by hand stays deleted. The result is a proposal.

## Recommendation

Three-way comparison by origin. It is the same idea as the AI proposal beside the user's work (deltas by id, merge
of own changes only), so it reuses `Delta`, merge and the proposal. A "Zurücksetzen" per object or plant brings back
the generated state on purpose.

In EWF projects origins can be stored only in the sidecar, keyed by element; full regeneration comes with the kloxy
format, where origin is an attribute of the object. Until then EWF projects get generation of new parts only.

## Consequences

- Generated objects need persistent ids and an origin attribute in the store.
- The generator keeps its last result per plant (derived, rebuildable from model and typical versions).
- Conflicts are findings with "Generator wollte …" and two actions: keep or take the generated one.
