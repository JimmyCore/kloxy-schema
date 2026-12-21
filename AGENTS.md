# Kloxy schematic engineering

Start with the [schematic blueprint](docs/reference/architecture.md). Its [work package map](docs/reference/architecture.md#work-packages)
covers feature development, file formats, agent behaviour, checks and performance. The
[shared scenario](docs/reference/schematic-integration.md) describes how the parts are verified together.

For the full schematic release use the [completion plan](docs/plans/schematic-completion.md),
[parallel handoff](docs/plans/schematic-completion.md#handoff-for-parallel-work) and
[release decision](docs/plans/schematic-completion.md#release-decision). In older worktrees read
`git show main:docs/plans/schematic-completion.md`.

For the [implementation order](docs/reference/architecture.md#integration-order), use the
[DRAFT handoff](docs/plans/checked-draft.md#handoff-for-parallel-work) for the checked first draft.
In an older worktree read `git show main:docs/plans/checked-draft.md`. The
[PLAN handoff](docs/plans/preplanning.md#handoff-for-parallel-work) covers partial inputs, room
types, decisions and readiness.

Local MCP work is on hold and is outside schematic release. For context see the
[MCP handoff](docs/plans/mcp.md#handoff-for-parallel-work) and
[tool and security contract](docs/reference/mcp-contract.md).
In an older worktree use `git show main:docs/plans/mcp.md`.

For work on agent context, similar circuits, reviewed examples or tool calls, see the
[INT handoff](docs/plans/schematic-intelligence.md#handoff-for-parallel-work). From an older worktree,
read the current plan with `git show main:docs/plans/schematic-intelligence.md`.

For plant context, principle and electrical links or functional verification, use the
[PLANT handoff](docs/plans/plant-reasoning.md#handoff-for-parallel-work) and
[proposed JSON contract](docs/reference/plant-context.md). From an older worktree run
`git show main:docs/plans/plant-reasoning.md`.

Choose coding work from [implementation](docs/STATUS.md#implementation). Check the owning plan before editing.
[Manual acceptance](docs/STATUS.md#manual-acceptance), inputs and measurements are tracked separately.
In an older worktree, compare your branch with `main`. Read the current list and blueprint with
`git show main:docs/STATUS.md` and
`git show main:docs/reference/architecture.md`.

See [repository conventions](CLAUDE.md), [documentation rules](docs/README.md) and the
[testing guide](docs/guides/testing.md). The [Studio vision](docs/reference/studio.md) is longer-term context.
