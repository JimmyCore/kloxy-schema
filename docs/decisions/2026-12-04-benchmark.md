---
title: A fixed AI benchmark measures the stages
status: accepted
---

## Decision
`tools/messlatte.ps1` runs fixed tasks on the sample project with a real model and writes rounds, cost and findings
to `docs/benchmarks/`. It costs money and runs only on request or after a stage. A self test without model runs in
`check.ps1`. One run varies; compare stages with two runs.
