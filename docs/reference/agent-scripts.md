# Agent scripts and automations

This page covers scripts in the editor. The [local CLI](engineering-sdk.md#available-workflows)
uses a separate, versioned subset of the SDK with its own permission checks. For a project
with declared TypeScript imports, use a [heating manifest](engineering-sdk.md#multi-file-windows-heating-jobs).
The declarations below describe the editor host.

The app and its built-in agents use the Rust domain interface `kxsdk::api`. The host adds tools that need workspace
state. The registry provides argument schemas for the [script types](kloxy.d.ts). Each call checks permissions, the
current task mode and the assigned area. The entire script is a single proposal step. A host rejection rolls back the batch
even when the script catches the exception. An uncaught script error also rolls it back.
Script bodies are self-contained. Module imports are rejected before dispatch.

## Agent definitions

In the company folder, `Agenten/<name>.json` contains a single agent definition. In the agent window, select an
editable agent and open **Skripte**. Load a definition as a draft, check its rights, then save it as a new agent.
The app assigns an id. Importing cannot assign the dispatcher role or a native built-in function.

```json
{
  "name": "Blattprüfung",
  "prompt": "Prüfe die Blätter und nenne offene Punkte mit Blattnummer.",
  "work": "engineering",
  "perms": { "read": true, "draw": true, "web": false },
  "tools": ["run_script", "list_pages", "get_page", "check_consistency"],
  "typicals": []
}
```

Omitting a list inherits permitted tools or typicals. An empty list blocks all entries. Helpers also inherit their
lead's limits. Use canonical names for typicals. The tool list includes the script entry point and each tool used
inside the script. The editor shows a signature after typing `kx.` and a tool name. Tab completes a suggestion.

## Scripts

Save TypeScript in `Automationen/<name>.ts`. The editor writes `kloxy.d.ts` alongside it. Open an existing file before
saving over it. The app reads the file again on every trigger. External changes run as proposals until approved by
saving the new version. A script can log progress with `console.log` and return a compact result. See the executable
[overview](../../kloxy/crates/kxcore/tests/it/ki/scripts/overview.ts) and
[circuit](../../kloxy/crates/kxcore/tests/it/ki/scripts/circuit.ts) examples.

Choose a trigger in **Skripte**. A local binding associates the agent and script with a UI command id, a new sheet,
saving or PDF export. Use **Deaktivieren** to remove a binding even if the file has moved. One script can be bound per trigger. The same script can combine multiple
actions in one transaction. Only a user action activates a binding. Calls made by the script do not trigger more
scripts. Accept a pending proposal and repeat the interrupted save or export to continue.

For a draft from a sentence, use **Entwerfen und testen**. Follow the task in chat. Retrieve the successful trial
with **Entwurf abrufen**. Only **Speichern und aktivieren** enables the automation.

Use **Befehle aufnehmen**, close the panel, work in the drawing and return to stop recording. Recordings use
`run_command` for agent-enabled commands and record drawing coordinates after snapping. Unsupported commands are
marked in comments. Check sheet numbers and selection handles before replaying on another project.
