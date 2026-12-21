# Kloxy schematic engineering

Start with the [schematic blueprint](docs/reference/architecture.md) and the
[one current work plan](docs/plans/checked-draft.md). Read the [handoff](docs/plans/checked-draft.md#handoff-for-parallel-work)
and take the next ready row in your section.

- [Agent 1](docs/plans/checked-draft.md#agent-1) owns verification, repairs, drawing quality and delivery.
- [Agent 2](docs/plans/checked-draft.md#agent-2) owns planning, catalogue, generation and the desktop workflow.

Use the [public Swiss baseline and original templates](docs/reference/schema-norms.md) for development
and offline checks without customer data. Keep unseen cases separate.
Use the [shared scenarios](docs/reference/schematic-integration.md) and [plant context](docs/reference/plant-context.md).
Check the [generated summary](docs/STATUS.md) and your row before editing. In an older worktree compare
your branch with `main` and read `git show main:docs/plans/checked-draft.md` and
`git show main:docs/reference/architecture.md`. Preserve changes from the other agent when merging.

Follow [repository conventions](CLAUDE.md), [documentation rules](docs/README.md) and the
[testing guide](docs/guides/testing.md). [Deferred work](docs/plans/checked-draft.md#deferred) is outside this assignment.
