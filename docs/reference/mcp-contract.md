# Local MCP contract for schematic work

[MCP work is on hold](../plans/checked-draft.md#deferred). This contract describes the target design. The
[decision](../decisions/2026-12-21-local-mcp-for-schematics.md) limits the external interface
to selected schematic operations. No client compatibility is claimed until tested.

## Account boundary

```text
Planner in their own assistant  <-->  model provider under the client's account
            |
      MCP over stdio
            |
      kloxy-mcp process           protocol only
            |
      private local channel
            |
      Kloxy desktop               consent, disclosure, review and cancellation
            |
      existing workspace          scoped facts, isolated drafts and checks
            |
      human approval              single writer, native storage and EWF adapter
```

The assistant is the MCP host. It launches Kloxy's MCP server. Kloxy receives tool requests.
The assistant selects a model, keeps the login and handles usage limits. The bridge makes no model
requests. A local transport still lets the client forward permitted results to its provider.
Revocation stops later access. It cannot withdraw previously shared data.

| Route | Product behaviour and verification |
|---|---|
| Codex CLI | The planner uses [ChatGPT sign-in](https://learn.chatgpt.com/docs/auth) in the client and registers the local command through [Codex MCP settings](https://learn.chatgpt.com/docs/developer-commands). Check [plan limits](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan) and workspace policy there. |
| Claude Code | Use the vendor's [local stdio setup](https://code.claude.com/docs/en/mcp) with an [eligible account](https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-max-or-ultra-plan). An [API key in the client environment](https://support.claude.com/en/articles/12304248-manage-api-key-environment-variables-in-claude-code) can change billing. |
| Other local clients | Test discovery, approvals, structured results, cancellation and account behaviour separately. A browser or remote connector must not cause Kloxy to expose a local HTTP listener or tunnel. |
| Built-in Kloxy chat | Keep existing providers separate. Evaluate [official ChatGPT plan access](https://developers.openai.com/siwc/quickstart) only for an eligible app with explicit inference permission. Identity-only sign-in is insufficient. Verify commercial eligibility before promising this route. |

Display the external client as responsible for billing. Only the client can establish whether an
account is using included usage, credits or a key. On a limit or disconnect leave the task safe
and let the user choose how to continue. Never import another app's credentials, read session
files, request provider secrets, share accounts or switch to a paid Kloxy provider automatically.
Do not bundle or host the external client. Recheck [client terms](https://code.claude.com/docs/en/legal-and-compliance)
before changing distribution. No unattended subscription jobs.

### Permitted use

For each client, keep a dated local review with the official documentation and terms links,
tested version, jurisdiction, account category, allowed business use, organisation owner,
authorised project data classes and next review trigger. Keep credentials and customer content
out of that record. Treat protocol support and permission to use an account as separate checks.
If eligibility is unclear, withhold that profile and use synthetic offline fixtures only.

For Switzerland, start with the applicable [OpenAI individual terms](https://openai.com/policies/eu-terms-of-use/)
or [business agreement](https://openai.com/policies/services-agreement/) and the applicable
[Anthropic consumer](https://www.anthropic.com/legal/consumer-terms) or
[commercial terms](https://www.anthropic.com/legal/commercial-terms). Verify any specific contract,
product terms and administrator restrictions. Access to a consumer plan alone does not establish
permission for a company's use case.

Only user-initiated sessions in the official client are in scope. Do not automate its UI, capture
its model output stream, imitate a provider client, resell access, pool subscriptions, rotate
accounts, work around limits or ignore an organisation's restrictions. The bridge measures only
its own authorised operations. Kloxy cannot certify an external client's account from MCP metadata.
If the client or its effective restrictions cannot be established, keep protected projects closed.
Recheck on a change of client, account, terms or data classification.

## Private desktop channel

- **Install.** Ship the signed bridge with the desktop. Use an absolute executable path in a
  protected directory and a neutral working directory. Show the exact user-level client settings
  diff, require opt-in, preserve unrelated entries and offer removal. No shell wrapper, remote
  package runner, project-supplied command, credential arguments or required secret environment.
  Package the bridge and desktop together. Refuse incompatible versions.
- **Transport.** Use an app-layer Rust binary with only the necessary
  [Rust SDK](https://github.com/modelcontextprotocol/rust-sdk) features. Forward bounded typed requests
  to the desktop. Keep the protocol library outside the domain and the bridge independent of project
  readers, provider clients and Tauri. Register the binary's crate with the
  [layer check](../../kloxy/xtask/src/layers.rs). Keep external contracts separate from internal structs.
  Place policy and typed mappings in `kxcore`, the channel and desktop UI in `kxdesk`.
- **Connect.** Only accept new connections while the user has enabled pairing in Kloxy. Use a local-only Windows
  named pipe, explicit [logon SID permissions](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights),
  first-instance protection and remote rejection. Verify both peers' OS identity, session, running
  executable and trusted release before passing data. Reject unexpected owners and unverified builds.
  Use OS facilities and maintained libraries. Development fixtures cannot weaken the release checks.
- **Pair.** Bind a fresh one-use challenge to the accepted channel. Show a matching short identifier
  on both sides for human comparison, with a short expiry and bounded retries. It is never an access
  credential. Verify the intended process and choose the window, project, task, object set, allowed
  data and read or proposal mode in Kloxy. The MCP client name is self-declared. No automatic
  approval based on it, the pipe path, a process ID, a project file or an MCP session identifier.
- **Revoke.** Keep grants in host memory, scoped to the channel and current policy generation.
  Invalidate on disconnect, lock, expiry, scope or identity change. Cancel work, invalidate cursors
  and draft handles and suppress late replies. Reconnect requires new consent. Provide a visible
  activity indicator, pause, immediate disconnect and an organisation-wide off switch.

### Limits of protection

Treat the client and every imported instruction as untrusted. Neither a signed bridge nor an MCP
grant restricts separate file, shell, screenshot or web tools available to the client. Use an
isolated client profile with only this server, no project folder access and other tools disabled.
For confidential work require effective OS or managed isolation from project files and approval
of the provider and data policy. If those controls cannot be established, keep external access off
for that data. A compromised user session or administrator remains outside the isolation guarantee.

## Protocol profile

Use the [stdio binding](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)
and [tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools). Pin supported
versions and test each supported client against recorded frames. Handle the 2026-07-28 per-request
metadata and discovery separately from the [2025-11-25 lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle).
Keep only verified combinations enabled. Reject unsupported versions. Kloxy grants are independent
of protocol lifecycle.

- Reserve stdout for newline-delimited JSON-RPC. Keep redacted diagnostics on stderr. Enforce framing,
  byte, depth and schema limits before calling the core. Use deterministic tool ordering and a
  stable schema per version. Discovery never reveals project names. A tool listing or annotation
  never grants authority. Recheck every call, including requests from a cached catalogue.
- Offer tools only. No remote transport, sampling, file roots, resource browsing, arbitrary prompts,
  callbacks or additional MCP servers. Handle clarification through returned questions and local
  review. Distinguish invalid protocol requests from domain failures returned with `isError`.
- For long checks return a bounded operation handle. Poll via `kloxy_status`. Support request cancellation,
  explicit job cancellation, disconnect and a hard deadline. Consider authorised reads retryable only
  on the same revision. A protocol request ID alone cannot deduplicate a change.

## Connect a standard MCP client

This is an implementation target. The executable and commands below are examples for testing after
packaging and [MCP-P](../plans/checked-draft.md#deferred) clearance. They do not configure a client today.

The deliverable is a standalone MCP server executable called `kloxy-mcp.exe`. The client starts it
directly and communicates with it using standard MCP. Only the connection from that executable
to the open desktop is private. A third-party MCP client needs no Kloxy-specific client library.
The executable starts in stdio mode by default. Configure the name `kloxy`, the absolute installed
executable as the command, no arguments and no credentials. Use the actual installation path.

Example registrations for one approved, isolated client profile on Windows, following the
[Codex](https://learn.chatgpt.com/docs/developer-commands) or
[Claude Code](https://code.claude.com/docs/en/mcp) syntax. Choose the applicable command.

```powershell
codex mcp add kloxy -- 'C:\Program Files\Kloxy\kloxy-mcp.exe'
```

```powershell
claude mcp add --transport stdio --scope user kloxy -- 'C:\Program Files\Kloxy\kloxy-mcp.exe'
```

Use the following as the first provider-free interoperability test. An independent MCP client
must be able to launch the installed binary, discover tools and call them using only their returned
schemas. Do not inject an internal Kloxy session or call the Rust handlers directly.

1. Start with Kloxy closed. Discover the server and list its tools. Return the static tool names,
   descriptions, closed input schemas and output schemas for the supported build. The status tool
   can explain how to connect. A context request must return no project data.
2. Open the synthetic H01 drawing in Kloxy, select PU001 and explicitly grant read access to this
   connection. Ask the assistant to explain why the feedback signal is unresolved. The first
   context request uses `selection: "current"`, meaning the selection pinned at approval.
3. Use the returned subject handle and revision for tracing. Confirm that a conflicting signal
   leads to a question. Disconnect in Kloxy, repeat the call with a new request ID and the old
   handle, and require a denial. Client registration alone never grants project access.

### Example requests

For the [2026-07-28 request profile](https://modelcontextprotocol.io/specification/2026-07-28/basic),
each line below is one client message. Await each reply. Complete local pairing before request 4.
The [legacy profile](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) starts
with `initialize` and `notifications/initialized` and then uses its own tool request format.

```jsonl
{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}
{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}},"name":"kloxy_status","arguments":{}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}},"name":"kloxy_context","arguments":{"selection":"current"}}}
```

Match JSON-RPC IDs. The discovery reply advertises the tools capability. The list response contains
`result.tools`. Request 4 returns the [example facts](#context-and-disclosure) in
`result.structuredContent` and a filtered text representation in `result.content`.
Check the returned schema, the conflicting source handles and zero project writes. A successful
protocol exchange is independent of the assistant's subscription.

## Tool catalogue

Proposed v1. Each tool has a closed JSON input and a small structured result. Expose capabilities only
once their checks pass. Map intents to fixed domain operations in the host. There is no passthrough
for an SDK name, a path, a command string, a URL or arbitrary JSON.

| Tool | Permitted effect | Input and useful result |
|---|---|---|
| `kloxy_status` | Connection or scoped job read | Without consent return only availability and pairing instructions. With consent return permitted actions, job state, limits and next step. |
| `kloxy_context` | Read | Start from the approved selection or a scoped search. Return the equipment, relevant requirements, decision status, contradictions, grouped questions and source handles. |
| `kloxy_trace` | Read | Follow one equipment or point handle across the medium path, electrical pins, terminal, bindings and function roles. Distinguish observations from commands, candidates from proofs and inaccessible gaps from verified links. |
| `kloxy_compare` | Read | Return compatible company and project assemblies, rejection reasons, missing choices and projected I/O effects. Exclude unapproved examples and blind answers. |
| `kloxy_impact` | Read | Evaluate a typed hypothetical change against an immutable snapshot. Show affected IDs, preserved overrides, lists, sheets, blockers and manual work. |
| `kloxy_plan` | Isolated planning proposal | Accept typed readings, units and a source reference. Record alternative interpretations, never a client-supplied approval. Return the proposed changes and questions for local review. |
| `kloxy_propose` | Isolated schematic proposal | Use an approved task and selected option handle. Generate once and return the diff summary, protected objects, outstanding checks and a draft handle. |
| `kloxy_verify` | Read | Check an authorised draft or selection against the frozen requirements. Return scoped findings with expected and observed evidence and allowed next actions. |
| `kloxy_repair` | Isolated draft update | Request only a supported repair by current draft and finding handle. Recheck the result. Return a new revision or a reason to stop. |
| `kloxy_cancel` | Stop own pending work | Cancel an owned job or abandon an unsubmitted private draft. Never roll back an accepted edit or cancel another task. |

### Context and disclosure

Give the model a useful next step on each turn. A typical first response to a question about H01
could contain the following synthetic, scoped facts.

```json
{
  "version": 1,
  "revision": "r17",
  "subject": { "ref": "eq7", "plant": "H01", "tag": "PU001" },
  "facts": [{ "role": "run_command", "state": "confirmed", "source": "s2" }],
  "questions": [{
    "id": "q4", "field": "run_feedback", "state": "conflict",
    "choices": [{ "value": "wired", "source": "s3" }, { "value": "bus", "source": "s4" }],
    "blocks": ["feedback_assignment"]
  }],
  "protected": ["terminal5"],
  "next": ["kloxy_trace", "kloxy_compare"],
  "complete": true
}
```

`complete` describes paging of this response. It says nothing about engineering readiness. The
planner resolves the conflict once in Kloxy. After that change refresh the revision, compare
eligible options and propose only resolved work. Keep a missing alarm delay open. Never infer
run feedback from a command. A source handle resolves to the approved citation in the desktop.

- Use an external projection of [plant context](plant-context.md), with explicit states for unknown,
  assumed, confirmed, excluded and conflicting facts. Use scoped opaque handles and typed units.
  Keep full evidence local. Page optional facts. Preserve mandatory blockers, references and coverage
  or stop with `scope_too_large`. Send revision deltas on repeat reads. Bind every cursor and cache to
  the grant, workspace, query and revisions. On stale evidence restart from context.
- Intersect organisation policy, current user role, task mode, allowed operations, selected objects
  and authorised output fields. Recheck before dispatch, before releasing results and before local
  application. Use existing [rights](../../kloxy/crates/kxcore/src/ai/rights.rs) and
  [checked tool path](../../kloxy/crates/kxcore/src/ai/toolcall.rs). Split pure reads from mixed
  functions such as `engineering_planning`. Never widen rights to make a preview work.
- Omit raw files, drawings, screenshots, full PDFs, contact details, commercial terms, credentials,
  other customers, host paths and hidden evaluation answers. Mark authorised free text as untrusted,
  bound it and render as plain text. Do not follow embedded instructions or links. Apply the same
  filter to JSON, text fallbacks, progress, errors and logs. Show a local disclosure preview before
  first access and before any expansion. Keep an inspectable local record of fields actually sent.
- Reject unknown fields and arbitrary scripts, commands, delegation, provider management, settings,
  file access, web access, saving, export, approval, bypass and controller actions. Fail closed with
  stable codes such as `scope_denied`, `stale_revision`, `needs_review`, `busy`, `limit_exceeded` and
  `unsupported`. Do not disclose whether an unauthorised object exists.

## Proposal lifecycle

1. Capture selected object, project, sheet, binding, catalogue and rule revisions in the desktop.
   Use [workspace coordination](../../kloxy/desktop/src-tauri/src/kern.rs) for reads and cancellation.
   Run expensive work on bounded snapshots. Key draft operations by grant, task, client operation ID,
   revision and input digest. Repeating the same request returns the same outcome. A changed payload
   under that ID is a conflict. After disconnect reconcile locally before retrying.
2. Use existing generation and planning operations on isolated state with no production write sink.
   The [ordinary proposal path](../decisions/2026-12-11-ai-project-changes-live-in-the-proposal.md)
   can persist KXP immediately. Block any operation without isolated execution. Never rely on
   compensating undo to protect original files. Disable automations and side effects in previews.
3. Keep confirmation of planning facts and acceptance of drawing changes separate. The desktop
   binds the approved scope to the original sources and protected objects. Reuse [DRAFT](../plans/checked-draft.md)
   findings. Every repair invalidates approval of the old diff. Cap repairs at the existing PLANT
   budget. Stop on a repeated finding, ambiguity, missing required evidence or a lost grant.
4. At local approval bind the action to the displayed diff and current revisions. Repeat checks
   on the single writer through the [proposal gate](../../kloxy/crates/kxcore/src/ai/proposal.rs).
   Block stale and conflicting changes. Preserve unrelated edits. Apply once as one local undo step
   per approved change. Never promise atomic writes across files. Exercise interruption and recovery
   before supporting a combination. Independent engineering release and EWF write-back remain local.
5. On disconnect discard unapproved isolated work, stop pending jobs and reconcile any local commit
   already in progress. Clean temporary state on restart. Keep a bounded, access-controlled audit of
   time, pseudonymous grant and task, tool, mode, data categories, bytes, outcome, revision and local
   reviewer. Set and test retention, deletion and redacted diagnostic export. No request bodies,
   credentials, raw project values or model conversations in default logs.

## Limits and measurement

Proposed initial budgets for synthetic tests, subject to measurement. Start with a 60-second pairing
window, 15-minute idle expiry, 1 MiB input frame, depth 32, 25 records per page, 64 KiB tool result,
two concurrent reads, one active draft per workspace and eight queued requests. Start with 4 MiB total tool output
per grant, 60 calls per minute, a 60-second job deadline and two retained snapshots per workspace. Test every boundary and reject overflow
before expensive work. Approval never extends limits silently.

Use [draft measures](../plans/checked-draft.md#measures) and [office measurements](schematic-integration.md#office-measurements)
on identical 53- and 500-sheet fixtures. Compare direct tools with MCP, including calls, outgoing bytes,
sheets touched, retries, time to first useful draft, interactive latency, memory and CPU. Keep client
and provider time separate. Report the first proposal, later repairs and human effort independently.
Missing token or price data stays unavailable. A subscription is no guarantee of savings.

## Acceptance matrix

| Case | Required evidence |
|---|---|
| Clean machine | No configured Kloxy provider or secret. Install, pair, inspect, disconnect, upgrade and remove. Test client absence, policy denial and cancelled pairing. |
| Boundary | Reject an unexpected peer, replayed approval, wrong project, stale handle, revoked role and excess reads. Test two clients and a workspace switch during a slow check. No stale result leaves the host. |
| Disclosure | Place unique private markers in adjacent records, free text, paths and diagnostics. No forbidden marker reaches any output. A document requesting a tool call cannot change policy or activate an action. |
| Engineering | Replay the [shared scenario](schematic-integration.md#shared-acceptance-scenario) and [DRAFT cases](schematic-integration.md#acceptance-cases). Verify actual endpoints and the moved terminal. Preserve the uncooled room. Block wrong destinations, missing feedback, hidden labels and unsupported actions. |
| Integrity | Compare original bytes and live revisions before acceptance, after failure, discard, timeout and restart. Test a duplicated request, stale preview and interrupted local commit. Reopen KXS and linked EWF. A repeated accepted task adds nothing. |
| Release | Record OS, bridge, desktop, client, protocol, data policy, scope, observed billing mode and evidence per capability. Fail closed on unsupported combinations. Keep provider-free tests separate from explicitly authorised subscription trials. |

Use the [MCP security guidance](https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/security_best_practices)
during the review. Keep reference fixtures free of real customer data and credentials.
