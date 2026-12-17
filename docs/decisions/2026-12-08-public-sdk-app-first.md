---
title: Public SDK, the app first, extensions per company
status: superseded
superseded-by: 2026-12-16-sdk-for-the-agents-not-for-customers.md
---

## Context
Customers want to build their own agents, automations and drawing functions. Today `kxsdk` has a tool registry
(`sdk::Spec`) and TypeScript scripts, but no public, stable interface; the agent runtime sits inside the core.

## Decision
`kxsdk` gets a public, versioned interface in domain terms, and the app uses only that interface. Order: scripts,
agents as declarations, automations and extension packages inside the app first; a CLI without a window and an MCP
server after that; Python later. Extensions stay per company (in the company folder, with a manifest and rights);
there is no sharing between companies and no marketplace for now.

## Consequences
Breaking the public interface needs a new major version and fails the compatibility suite. Rights in the manifest are
checked by the script runtime; signatures are not needed while extensions stay inside one company. Plan:
[SDK](../archive/sdk.md).
