# Kloxy schematic engineering

Start with the [schematic blueprint](docs/reference/architecture.md) and the
[one current work plan](docs/plans/checked-draft.md). Follow the [next iteration](docs/plans/checked-draft.md#next-iteration)
across both [implementation columns](docs/plans/checked-draft.md#implementation-packages).
One engineer owns 1A–6A and 1B–6B through review, tests and merge. Coordinate the
[acceptance packages](docs/plans/checked-draft.md#acceptance-packages) while preserving independent review.

Use the [public Swiss baseline and original templates](docs/reference/schema-norms.md) for development
and offline checks without customer data. Keep unseen cases separate.
Use the [shared scenarios](docs/reference/schematic-integration.md) and [plant context](docs/reference/plant-context.md).
Check the [generated summary](docs/STATUS.md) and your row before editing. In an older worktree compare
your branch with `main` and read `git show main:docs/plans/checked-draft.md` and
`git show main:docs/reference/architecture.md`. Preserve changes from the other agent when merging.

Follow [repository conventions](CLAUDE.md), [documentation rules](docs/README.md) and the
[testing guide](docs/guides/testing.md). [Deferred work](docs/plans/checked-draft.md#deferred) is outside this assignment.
