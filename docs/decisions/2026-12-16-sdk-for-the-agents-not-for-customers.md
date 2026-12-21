---
title: SDK for the built-in agents, none for customers yet
status: superseded
superseded-by: 2026-12-21-local-mcp-for-schematics.md
---

## Context
The SDK was meant for the built-in AI agents. The plan had grown into a product for customers: a public, versioned
interface, extension packages per company, a developer guide, a CLI and an MCP server. The user does not want an
interface for customers yet.

## Decision
The SDK stays as the interface of the built-in agents and the app (domain terms, transactions, rules in one place,
proposals, generated types for the agent scripts). Extension packages, the developer guide, the CLI and the MCP server
(SDK-6 to SDK-8) are dropped. No compatibility promise to outside code.

## Consequences
Internal interfaces may change when the app and the agents change with them. Supersedes
[public SDK, the app first](2026-12-08-public-sdk-app-first.md).
