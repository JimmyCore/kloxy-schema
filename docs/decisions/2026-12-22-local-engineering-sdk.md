---
title: Give coding agents a local engineering SDK through a bounded project runner
status: accepted
supersedes: 2026-12-21-local-mcp-for-schematics.md
---

## Context

A coding agent needs to inspect a project, author scripts, execute them repeatedly and use
structured findings without operating a window. The [previous decision](2026-12-21-local-mcp-for-schematics.md)
reserved external versioning for a future MCP transport. The [existing scripts](../reference/agent-scripts.md)
run inside an active workspace. Some [project edits](2026-12-11-ai-project-changes-live-in-the-proposal.md)
persist immediately. A reversible edit alone cannot isolate an external run.

## Decision

Support a [versioned local contract](../reference/engineering-sdk.md) consisting of a packaged
command line, generated TypeScript declarations for a reviewed engineering subset, JSON schemas,
examples and conformance tests. Run one job per invocation. The Rust SDK, internal registry,
desktop IPC, legacy macros and raw file access remain private. Keep the existing desktop interaction
path available independently. The CLI requires no assistant account, API provider, server or MCP.

Follow the [Studio module boundaries](2026-12-18-studio-module-boundaries.md). Desktop and
headless hosts share workspace use cases, rights and the sole writer. New drafts are editable in an
authorised output folder. Existing projects receive isolated proposals. Only the planner can accept
a change into the original or authorise issue. Opening a project never executes its scripts.
Kloxy restricts its runner. The host environment must separately restrict a coding agent that
can execute other commands.

MCP remains [deferred](../plans/checked-draft.md#deferred). Retain the [local-only design](../reference/mcp-contract.md)
if explicitly resumed, including per-project consent, limited disclosure, proposals, human review
and separate client eligibility checks. No automatic account use, token reuse, subscription proxy,
remote service or general command interface. The CLI supplies no implicit MCP permissions.

## Consequences

Version the exported contract separately from storage formats, the desktop and module implementations.
Test compatibility against installed binaries with no source tree or provider. Keep the
[work packages](../plans/checked-draft.md#coding-agent-workflow) in the shared plan. Schema ships
first. Future controller and HMI modules consume the same identities and reviewed facts, with
separate target verification and deployment authority.
