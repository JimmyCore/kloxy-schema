---
title: Offer a local MCP server for reviewed schematic work and keep the SDK internal
status: superseded
superseded-by: 2026-12-22-local-engineering-sdk.md
supersedes: 2026-12-16-sdk-for-the-agents-not-for-customers.md
---

## Context

Planners want to use their own subscription in an external assistant. The
[previous decision](2026-12-16-sdk-for-the-agents-not-for-customers.md) excluded MCP together with
a public SDK. The existing agent tools include commands and project operations that can write
[before proposal acceptance](2026-12-11-ai-project-changes-live-in-the-proposal.md).

## Decision

- Offer a separate, opt-in local [MCP server](../reference/mcp-contract.md) for a small set of
  schematic tasks over stdio. The client owns the model, account and billing. Kloxy controls
  disclosure and engineering actions for one approved scope in one open desktop workspace.
- Start with scoped reads. Run proposals on isolated state. Only a person in Kloxy can confirm
  requirements and apply a checked change. Reuse domain operations and the existing writer.
- Require documented rights for the client, use case and data. Exclude account sharing, token reuse,
  service intermediation and any bypass of provider or organisation restrictions.
- Keep the SDK, internal tool registry, scripts and low-level drawing tools private. Only the
  selected MCP contracts have an external version. Public extension packages, a general command
  interface and remote access remain outside this decision.

## Consequences

The [MCP plan](../plans/mcp.md) adds a transport adapter and independent security tests alongside
[DRAFT](../plans/checked-draft.md). Existing built-in agents, provider settings and file formats
remain usable with MCP disabled. A subscription inside Kloxy's own chat requires separate provider
support and approval. A local connection can still disclose data to the client's model provider.
