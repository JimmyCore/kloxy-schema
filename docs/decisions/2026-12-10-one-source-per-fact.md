---
title: One source per fact; everything else refers by id
status: accepted
---

## Context

A project links schematics, plants of several trades, companies, offers, orders, the device list and documents.
Every copy of a fact (a client's address in a title block, a quantity in an offer, a plant name in a list) can drift
from its source, and nothing tells which one is right.

## Decision

- Each fact has one owner object. Everything else holds a reference by id and reads the fact through the field
  catalog. Text is never copied to show it elsewhere.
- Deleting an object that is still referenced is refused with the list of its uses; renaming changes it everywhere,
  because nothing holds the old text.
- A value taken from outside the project is either linked (kept by key and source, read live, flagged when missing)
  or frozen (stored with source and time, compared on demand, never refreshed silently). Frozen is used only where
  the moment matters: a sent offer, an issued revision.
- Derived values (tags, counts, quantities from the model) are never stored as data; they are computed.
- Every change is an operation on a store, checked by `kxsdk::rules`, one undo step; the same for UI, list grid, AI
  and SDK.

## Consequences

- The field catalog is the one way to read a field across object kinds.
- Company-wide objects (companies, people) are master data behind a repository, linked from projects by key.
- Some fields a planner expects to type are read-only where they are derived or owned elsewhere; the UI leads to the
  owner.
