# Kloxy schematic engineering

Start with the [schematic blueprint](docs/reference/architecture.md) and the
[one current work plan](docs/plans/checked-draft.md). Read the [implementation packages](docs/plans/checked-draft.md#implementation-packages)
and take the next ready package in your column. Own it through implementation, tests and merge.
Follow the [acceptance assignments](docs/plans/checked-draft.md#acceptance-packages) for evidence.

- [Agent 1](docs/plans/checked-draft.md#agent-1-closeout) owns 1A–6A for the SDK, checks, repairs and release report.
- [Agent 2](docs/plans/checked-draft.md#agent-2-handoff) owns 1B–6B for projects, catalogue, generation and the editor.

Use the [public Swiss baseline and original templates](docs/reference/schema-norms.md) for development
and offline checks without customer data. Keep unseen cases separate.
Use the [shared scenarios](docs/reference/schematic-integration.md) and [plant context](docs/reference/plant-context.md).
Check the [generated summary](docs/STATUS.md) and your row before editing. In an older worktree compare
your branch with `main` and read `git show main:docs/plans/checked-draft.md` and
`git show main:docs/reference/architecture.md`. Preserve changes from the other agent when merging.

Follow [repository conventions](CLAUDE.md), [documentation rules](docs/README.md) and the
[testing guide](docs/guides/testing.md). [Deferred work](docs/plans/checked-draft.md#deferred) is outside this assignment.
