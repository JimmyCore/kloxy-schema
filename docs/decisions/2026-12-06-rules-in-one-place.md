---
title: Rules are checked in one place
status: accepted
---

## Decision
`msproject::rules::check` compares the state before and after every step and rejects violations with a domain
message. Mouse input and every AI tool go through it; the whole step is rolled back. New rules go there, not into
single tools. Each rule has a test that goes the UI path (`input_answer`).
