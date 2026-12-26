# Kloxy interfaces

Use the interface actually available in the current session. Stay inside the authorised project. Without access, give a provisional concept from the supplied brief, disclose what is unread and request the smallest useful input. Never claim a project lookup or drawing change without a result.

## Coding agent

Check `kloxy-cli help --json` and `kloxy-cli capabilities --json`. For a selected KXP read `kloxy-cli native info Project.kxp --json`. Use its revision as BASE in `kloxy-cli native query Project.kxp --scope project --revision BASE --json`. Supply one JSON object via stdin per call. For a private H01 job use `inspect --job DIR --scope project --json` and `query --job DIR --scope project --revision BASE --json` instead.

For version 1 with advice, read `native types` for AgentPlan, AgentComparison,
AdviceRequest and DrawingReview. On a selected project run
`kloxy-cli agent plan Project.kxp --revision BASE --json` with this stdin example.

```json
{"version":1,"capability":"advice","brief":"Zeichne mir eine Heizung","request":{"targets":["principle"]}}
```

Supply only interpreted, supported requirements in request. An unscoped request
returns a scope decision. Read existing groups and check drawings before asking.
On a later turn pass the agreed key and roles. Carry deferred keys and delegated
choices forward. Repeat the advice inside a drawing batch before draw. A read
alone grants no authority. Compare project.drawingReview before requesting a
copy. Reopen the resulting KXP through native info and native verify for supported
profiles. No script is needed to edit the copy.

Use the refusal input from `agent contract` to check unsupportedCapability.
On incompatibleVersion or missing capability, stop the dependent operation.
On draftChanged read the project again and recompute the request.

Pick queries by need. Substitute exact keys from the returned project. Continue paged queries with the returned `next` as `offset` where needed.

| Need | Example input |
|---|---|
| Identify the scope of an open request | `{"op":"intake","target":"brief"}` |
| Compare a selected group with cited roles | `{"op":"intake","target":"principle","key":"H01","required":["pump","valve","sensor","sensor"]}` |
| Find candidates | `{"op":"overview"}` or `{"op":"search","text":"Pumpe"}` |
| Inspect a plant | `{"op":"assembly","key":"H01"}` |
| See points, channel references and gaps | `{"op":"trace","key":"H01.PU001"}` |
| Compare cited values | `{"op":"evidence","key":"H01.PU001","property":"communication"}` |
| Identify electrical planning blockers | `{"op":"readiness"}` |

Use intake only when advertised. Supply roles from the actual brief. Check each target separately. An incomplete scope cannot prove absence. Inspect planningBlocked, missingRoles and field blockers before requesting a drawing preview. A missing plan still requires checking existing equipment.

Check the installed contract. A readiness query without a target currently evaluates electrical planning. Keep the result scoped to that target. Overview omits details. Trace can show a channel reference even when physical continuity or product evidence is missing. Trace the equipment key and inspect its returned points. Individual point keys may be rejected. Ask for evidence only on fields with a source. Empty questions in a trace do not clear blockers. If the build lacks drawing inspection, preserve the uncertainty.

When native types include advice, use a context-only native batch operation such as
`{"op":"advice","request":{"key":"H01","targets":["principle","electrical"],"required":["pump"]}}`.
Resolve next from permitted evidence before asking one question. Carry delegated pump and deferred keys
across replies. Check the proposed paths against the frozen basis before placement. See
[planning advice](../../../reference/engineering-sdk.md#planning-advice) for the request and limits.

For a supported native preview use the installed types and `native batch Project.kxp --revision BASE --preview` with the versioned request on stdin. Use the repository's `docs/reference/engineering-sdk.md` when available. Check execution scope, skipped work, unresolved gaps and verdict. Stale revision errors require a fresh read. Bundled examples contain training data and cannot supply project facts.

## Built-in agent

Use only exposed tools. Read `engineering_planning` with an appropriate `target` (`brief`, `principle`, `hardware`, `electrical`, `workshop`), no rows or token. Use `scope` for a known planning key and page with `offset` against `total`. Check linked scopes separately. Compare actual plants and aggregates via `engineering_table`, relevant sheets and `engineering_missing` where available. An empty planning snapshot requires a scope check even with zero blockers.

Preview cited rows at the returned `planning_revision` without a token. For schedule capture use `engineering_capture` with `preview: true`. Keep defaults and unspecified choices distinct. A token belongs to its exact preview and grants no engineering approval.

For a resolved scope, use `engineering_generate` with `preview: true`, source-backed expectations and the relevant planning revisions. Respect any stricter host prerequisites. Use `engineering_review` and `check_consistency` where supported and report uncovered checks. A helper that cannot ask questions returns the unresolved decision to the lead before dependent edits.
