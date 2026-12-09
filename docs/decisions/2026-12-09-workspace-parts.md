---
title: The workspace is split into document, view, tool and AI
status: superseded
superseded-by: 2026-12-09-document-part-visible-in-core.md
---

## Context
`kxcore::Workspace` holds about forty fields side by side: the open session and its sidecar data, undo history,
derived caches, selection and visible page, tool state, clipboard, AI runtime. Every feature reaches into all of
them (`session` about 1050 uses, `tool` about 450, `selection` and `sel_page` about 160 each), so a feature cannot be
read or tested without the whole workspace.

## Decision
The workspace becomes four parts, each a struct of its own with its own methods:

- **Document**: what is open and what follows from it: session, path, sidecar plant model, symbol book, locks,
  change counters, undo history and the caches derived from the document.
- **View**: what the user looks at: selection and its page, the visible page, jumps along references, arrow key
  steps, clipboard, status message.
- **Tool**: the drawing tool state, its caches and the large fields of the last input answer.
- **AI**: the agent runtime and whether an AI command is running.

Settings stay outside the workspace (`kxcore::settings`, per process). The parts are moved one at a time, view and
tool first, each in its own checked commit. Code outside a part reads and changes it through the part's methods;
direct field access stays inside the part's module.

## Consequences
`Workspace` keeps the wiring between the parts (commands, rule guard, undo steps). A feature that needs only the
document takes `&Document` and can be tested without view or tool.
