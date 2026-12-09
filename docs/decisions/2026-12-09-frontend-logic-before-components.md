---
title: Large frontend components are split logic first
status: accepted
---

## Context
`ai/Chat.tsx` (about 1200 lines, the voice part entangled with the chat) and `sheet/controller.ts` (about 1170 lines)
mix state logic with rendering and input wiring. There are no UI tests that would catch a broken split; the frontend
tests run pure modules with `node --test`.

## Decision
Pure logic leaves these files first, into modules without React or DOM, each with tests under `desktop/tests`: the
voice state flow of the chat, the input mapping of the controller. The components themselves are split only after
the user has checked the result by hand in the app.

## Consequences
A split of a component needs a hand check by the user; the logic parts can be merged after the check passes.
