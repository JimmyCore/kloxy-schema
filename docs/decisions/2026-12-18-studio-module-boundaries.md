---
title: Independently testable Studio modules with typed contracts
status: accepted
---

## Context

[One engineering project](2026-12-18-kloxy-studio.md) spans disciplines with different release risks, vendor
dependencies and performance needs. A change to a controller adapter should leave the HMI and drawing code alone.

## Decision

Apply Clean Architecture within the [existing layers](../reference/architecture.md). Each capability owns its
rules and exposes a small typed interface that works without the Studio UI. Put the contract a use case needs
in an inner layer. Supply concrete adapters at the application boundary. Peer features stay independent.

Use polymorphism where behaviour varies. Rust traits let different stores, generators or simulation backends
satisfy the same contract. Use concrete types for ordinary data and enums for closed sets of alternatives.
Keep vendor choices out of domain rules. Compose trusted modules in process by default.

The core owns mutable workspace state. Modules read scoped inputs and return results or proposed edits.
Studio checks permissions, revisions and domain rules before applying changes. Live operations require a
separate authorised path. A trait defines behaviour and provides no security isolation.

## Consequences

Each module can run its tests with local fixtures. Implementations share contract tests. Verify interactions,
failure handling and latency in [Studio integration scenarios](../reference/studio.md). Interfaces remain
[internal](2026-12-16-sdk-for-the-agents-not-for-customers.md). Isolate untrusted execution outside the core.
