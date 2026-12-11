---
title: The links of a project object come from the references of the project model
status: accepted
---

## Context

The project window should reach an offer, an order or a document from the plant it belongs to, and the other way
round. Every kind already states what it refers to (`Linked::refs`), and the project answers who refers to an object
(`Project::uses`), which the invariants use to refuse deleting what is in use.

## Decision

- `Workspace::object_links` returns both directions from those two functions, filtered to the kinds the tree shows.
  No kind has code of its own for its links; a new kind that refers to another appears in the tree by stating its
  references.
- The project tree opens the window of an object on that object (`desktop/src/project/focus.ts`). A window that is
  open follows.

## Consequences

- Links stay consistent with the invariants: what blocks a delete is exactly what the tree shows as "refers to this".
- Attribute values that point at an object are not shown as links.
