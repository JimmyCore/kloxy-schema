---
id: NORM
title: Schematics that follow the norms, checked by a pipeline in the app
status: ready
---

## Goal

A planner draws to the highest standard and can show it: the rules of the norms, of the company and of the client are
checked by a pipeline in the app that runs on its triggers, stops a release that breaks them and proposes fixes. See
the decision [norm check as a pipeline](../decisions/2026-12-11-norm-check-as-a-pipeline.md). Profiles of norms and
clients come from [settings](../archive/settings.md) (SET-8); the pipeline runs on the kloxy model
([EWF as an adapter](../archive/ewf-adapter.md)).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| NORM-1 | Provide licensed sources and applicable editions | The trade owner confirms access, scope and editions for IEC 81346-1 and -2, IEC 61082-1, IEC 61355-1, IEC 60617, EN 60204-1, IEC 60445, NIV/SN 411000 and VDI 3814 where applicable. Record the agreed document classification, including the DCC to ICC transition. | open (data) |
| NORM-1a | Map rule IDs to verified clauses | After NORM-1, prepare `docs/reference/norm-rules.md` with edition, clause, method, scope and default severity per rule. Resolve discrepancies with secondary sources and mark unverified coverage explicitly. Keep licensed text outside the repository. | open (data) |
| NORM-2 | Rule catalogue in the code: a typed rule (id, clause, severity, scope sheet or project, optional fix); the check commands (connections, designations, standard, channel texts, pipes, attributes, devices) become rules of it; findings carry element ids and a fixed order | every existing check runs as a catalogue rule with the same findings; a test lists rules without clause and finds none | done |
| NORM-3 | Missing rules: different potentials connected (L1 with N), a pin name twice on a device, a PLC channel used twice, a tag twice in the project, a contact without coil, more contacts than the article has, conductor colours by potential (EN 60204-1, IEC 60445), cross references and contact mirrors complete, title block fields filled, sheet order and document kinds of the profile (IEC 61355) | each rule finds its fault in a test sheet and nothing on the reference project | done |
| NORM-4 | Pipeline and runner: the pipeline file (steps, parameters, triggers, gate) with a generated schema; the runner runs the steps on the model and keeps a report per run (steps, findings, time) with the project, the runs as a history | a pipeline from a file runs by hand and on saving, its report reopens with the project | done |
| NORM-5 | Gates: a red gate stops PDF, print, release and EWF write-back; overriding needs a reason that the revision keeps; the status bar shows the last result; a release carries its report as a check record in the PDF | a release with an error is stopped; overridden with a reason, the reason is in the revision and in the record | done |
| NORM-6 | The pipeline editor without code: steps as blocks in a list (add, remove, order, switch off), parameters as forms from the schema, a trial run on the open project; layers of profile, company and project with the origin of each step shown | a planner builds a pipeline in the app, runs it, and a project adds a step without changing the company pipeline | done |
| NORM-7 | Fix blocks: renumber, recolour conductors, fill title block fields, complete cross references; each as a proposal, one undo step | each fix turns its finding green on a test sheet and undoes in one step | done |
| NORM-8 | Shipped pipelines: basic IEC check, release check, and those of the client profiles (AKS Kanton Bern, UZH) | the shipped pipelines run green on the reference project and red on the test sheets of NORM-3 | done |
| NORM-9 | Review the reference project and release findings | After NORM-1a an experienced electrical planner reviews the drawing, valid exceptions and false positives. Record object IDs, corrections and the clean rerun. Route confirmed rule defects to implementation with a failing example before sign-off. | open (review) |
| NORM-10 | Script block: a step runs a script of the internal SDK (automations) inside the same gate and report | a company script runs as a step and its findings appear in the report | done |

## Company checks

The release, Bern and UZH profiles add company and attribute checks and provide release, PDF, print
and write-back triggers. A client pipeline checks addresses without applying settings to the project.
Validate the reference installation separately before signing off on its compliance.

Add the company check rule and enter the stem of a TypeScript file from the company folder
`Automationen`. The read-only SDK exposes `kx.list_pages()`. Return an array of findings with a sheet number,
a message and optional severity. A missing script, an invalid result or an execution failure blocks the gate.

    return kx.list_pages().filter(p => !p.title.trim())
      .map(p => ({page: p.page, text: "Blatttitel fehlt", severity: "error"}))

## Notes

- Use the [settings profiles](../archive/settings.md) for client rules and the [automation engine](../archive/sdk.md) for script steps. Both dependencies are available.
- Until NORM-1a is complete, distinguish unverified citations from primary-source checks. See
  [schema norms](../reference/schema-norms.md).
