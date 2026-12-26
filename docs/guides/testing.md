# Testing

Binding for every session, human or agent, that changes code or tests. The [completed test plan](../archive/testing.md) records the test levels and their acceptance criteria.

A test has three jobs: it proves a function does what it should, it fails loudly when it no longer does, and the next
agent finds it before writing a second one. A test that checks nothing, skips silently or cannot be found does more
harm than good.

## 1. Workflow

### Before writing

1. **Search whether the test exists.** Search for the command, tool or function, not a file name:
   `rg -l "dev.aux|fn aux_" kloxy/crates/*/tests kloxy/crates/*/src`. Extend an existing test of the
   same function instead of adding one next to it.
2. **Pick the lowest layer that can show it.** A rule in the model (`kxmodel`) before `kxewf::Session` before
   `kxcore::Workspace`. An in-memory unit test runs in milliseconds, a test through the whole core in seconds.
3. **Pick the place** (section 3).

### Levels: what runs when

| When | Command | Runs | Time |
|---|---|---|---|
| While working | `cargo xtask check --crate kxcore --filter zeichnen::` | Clippy of the crate, only the tests whose name contains the filter | seconds |
| Before a commit | `--crate <touched crates>` and `--fast` | all tests of the touched crates; formatting, Clippy, docs, layers, TypeScript | 1–5 min |
| Merge | `cargo xtask merge <branch>` runs `check` | crates changed since main and every crate using them; the ratchets; TypeScript and UI tests if the frontend changed; xtask if it changed | depends on the change |
| Verification, before a release | GitHub workflow `check` (deep), started by the user; locally `cargo xtask verify` | everything on main, deep probes `tief_…` included | 20–30 min |

- `--filter` is a part of the test name: an area (`zeichnen::`, `tools::`), a file (`zwischenablage::`) or a word
  (`paste`). Tests are named after their place, so the area of the file you changed is the filter.
- Never run `check`, `--all` or `--deep` by hand before a merge: the merge does it, once, in the queue.
- Red is red, even if the failure seems "not mine": find the cause, tell the user, do not commit.
- A test that flickers under load (timing) is rerun alone and named in the report. It is not set to `#[ignore]` and
  its expectation is not weakened to get green.

### Into main

- Commit, then `cargo xtask merge <branch>`, once per finished stage. It takes a ticket in the machine-wide queue
  (`.git/kloxy/queue/`), merges main in, runs `cargo xtask check` unless the gate already lets the commit pass, and
  fast-forwards main in the main folder. Keep working while the merge waits.
- **What `check` selects** (`kloxy/xtask/src/affected.rs`): a crate whose files changed, and every crate that depends
  on it (also as dev-dependency). A crate not selected is identical to main, which passed. Markdown and `docs/` select
  nothing; the workspace manifest, lock file, toolchain, xtask, shared test data (`kloxy/testdata/`, the sample
  project) or an unknown file select everything. The ratchets (`kxtest`, `kxewf` `architektur::`) always run.
- **A test that reads a file outside its crate** (a frontend file, a reference in `docs/`) is listed in
  `READ_BY_TESTS` there, or a change of that file would not run it.
- Something is done only when the merge passed. If the check fails, fix it on the branch, commit, merge again.

### Verification

- The user starts the GitHub workflow `check` with the deep probes on main by hand (Actions, check, Run workflow),
  regularly and before every release build. Agents never start it.
- Locally the same: `cargo xtask verify` checks main completely in the worktree `verify-main` and writes one line to
  `.git/kloxy/verify.log` (output of the last run: `.git/kloxy/verify-last.txt`); `--status` shows the last result.
- A red verification is fixed before new work: what failed there slipped through a merge (a flickering test, a deep
  probe, an input file missing from `READ_BY_TESTS`).

### After touching a test file

- The ratchets (section 6) count old patterns. Whoever touches a file converts it and **lowers the limit** in
  `crates/kxtest/tests/sperrklinke.rs` to the new count. It may never rise.

## 2. Kinds of tests

| Kind | Where | Data | Runs |
|---|---|---|---|
| Unit | in the source file `#[cfg(test)] mod tests`, or next to it `<module>_tests.rs` (in `src/`) | built in memory | always |
| Domain (integration) | `crates/<crate>/tests/it/<area>/<topic>.rs` (section 3) | Mehrzweckhalle Nord or a sheet in memory | always |
| AI tool | `kxsdk/tests/it/tools/<topic>.rs`, `kxcore/tests/it/ki/<topic>.rs` | Mehrzweckhalle Nord (required) | always |
| EWF compatibility | `crates/kxewf/tests/it/korpus/` (read and write byte-exact) | `vendor/`, `Schema_A3` | always |
| Ratchet | `kxewf/tests/it/architektur/rohzugriffe.rs`, `kxtest/tests/sperrklinke.rs` | source code | every merge |
| Budget | `kxcore/tests/it/tempo/`, name `budget_…`, `#[ignore = "budget: <why>"]` | generated project of about 50 sheets, kept in `kloxy/target/tempo/` | final verification only, alone after the test pool |
| Deep probe | name `tief_…`, `#[ignore = "tief: <what and how long>"]` | grids, all sheets, all wires | `verify` only |
| Tool for humans | `#[ignore = "<reason>"]` **without** `tief_` | real customer schematic, keychain, company folder | never automatically |

A test over 5 s is either a domain test (make it faster: fewer sheets, smaller sheet, shared fixture) or a deep probe. Measure a
test alone (`--test-threads=1`): in a parallel run its time is up to ten times longer, because all tests share the
cores.

**One scenario, one test, at the lowest layer.** A rule of the model is tested in `kxmodel`/`kxewf`, a tool in
`kxsdk`, and `kxcore` only tests what the core adds (input, undo steps, commands, proposal). The same scenario is not
tested again one layer up "to be sure": the upper test checks that the path is wired (one case), not the rule again.
A test that only prints, or only shows that nothing panics, is no test.

## 3. Where a new test goes

**One test binary per crate.** Domain and integration tests live in `crates/<crate>/tests/it/`: `main.rs` names the
areas, every area is a folder with `mod.rs`, in it one file per function. No new file directly under `tests/` (each
would be a binary of its own to build and start). Exception: `kxtest/tests/sperrklinke.rs`.

| Crate | Areas under `tests/it/` |
|---|---|
| `kxcore` | `ki`, `zeichnen`, `geraete`, `projekt`, `listen`, `symbole`, `prinzip`, `sps`, `kern`, `tempo` |
| `kxewf` | `korpus`, `netze`, `leitungen`, `geraete`, `blatt`, `listen`, `architektur`, `untrusted`; shared helpers in `common.rs` |
| `kxsdk` | `devices`, `files`, `tools` (helper `Fx` in `fx.rs`) |
| `kxcatalog` | `catalog`, `types`, `import`, `search`; shared helpers in `common.rs` |
| `kxproject` | `project` (helper `sample()`, `ok`, `refused` in `fixture.rs`), `fields` |
| `kxkxp` | `format` (fixture in `fixture.rs`), `untrusted` |
| `kxadapter` | `adapter`, `domain` (`kxsdk` on EWF projects), `ewf`, `sync`, `twin`, `untrusted` |

**By function, never by origin.** The file is named after what it checks: `zeichnen/einfuegen.rs`,
`zeichnen/griffe.rs`, `geraete/artikel.rs`, `sps/station.rs`, `projekt/csv.rs`.

New files named after a work round, review, date or stage are forbidden. One collection is left:
`zeichnen/workspace.rs` (1300 lines). **Add nothing there.** Whoever changes a test in it moves it to the file of its
topic (`setzen`, `leitung`, `griffe`, `verschieben`, `hilfslinien`, `verbinden`, `auswahl`, `treffer`,
`vorschau_klick` …).

Helpers shared by an area live in a module of that area, e.g. `zeichnen/hilfe.rs` (working copy with an enlarged
sheet 102, input events, objects of the test sheet; `use super::hilfe::*;`), not copied into every file.

**All tests of a binary run in one process, at the same time.** A test that needs process-wide state takes the mark
for its thread: company folder `kxcore::projdata::CompanyDirHere::enter(dir)`, settings
`kxcore::settings::SettingsHere::enter()` (then `settings::update` and `set_file` only affect this test). Never
`set_company_dir` or settings without the mark: they would apply to every test of the binary.
`SettingsHere::enter()` also gives the thread a company folder of its own (until `CompanyDirHere` names another), so
nothing it writes lands in the default folder of the profile that every test without a mark shares: a test that writes a
company standard or symbols needs the mark, else it disturbs the others.

A fixed bug gets its test with the function that was wrong (a paste bug in `clipboard.rs`), with one sentence about
the bug in a comment. The place does not depend on the round in which it was found.

If no file exists for the topic, create one named after it: lower case, English, one term of the function
(`terminals.rs`, not `terminals_fixes.rs` or `review4.rs`), and add it to the area's `mod.rs`. Existing German file
and folder names are not renamed in bulk; new files are always English.

## 4. Data

### 4.1 Domain tests on the own sample project

Domain logic and AI tools are tested on **Mehrzweckhalle Nord**, as a working copy through `kxtest`:

```rust
let p = kxtest::Projekt::mehrzweckhalle("move"); // copy in temp, removed on drop
let mut w = kxcore::Workspace::open(p.path());
let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma()); // only if the test needs a company folder
```

Domain functions of `kxsdk` on the sample opened from EWF are tested in `kxadapter/tests/it/domain/` (helpers
`sample(name)` and `open_sample(name)`, sheet 102 loaded); `kxsdk` itself does not know EWF.

| Sheet | Content |
|---|---|
| 1 | cover sheet |
| 100 | principle diagram (plant L01, location TZ01), linked to the sensors `-104R2/R4` |
| 101 | supply: `-101X1`, `-101Q1`, `-101F2`, `-101T2` |
| 102 | fan power section: contactors `-102Q2/Q4/Q6` (MKon_Q), terminals `-102X2`, motors `-102M2/M4/M6` |
| 103 | PLC station `-103A2` |
| 104 | field devices: terminals `-104X2/X4`, cables `-104W2/W4`, sensors `-104R2/R4` |
| 105 | safety chain |

Header: tags by path (`bmk bks…`), plant L01, location TZ01.

**The original stays unchanged.** It is the sample of recordings and website. If a test needs something it lacks
(contact mirror, auxiliary switch, cabinet, terminal plan, list sheet), the test builds it on its copy with the app's
own commands, or works on a new sheet of the copy.

### 4.2 Foreign data

- `Schema_A3` only for EWF compatibility in `kxewf`. Use the hall or an in-memory sheet for domain tests.
- `vendor/` (public download, symbol libraries) only through `kxtest::vendor("…")`.
- The customer schematic never in tests, test data or output.

### 4.3 Missing data is an error

A missing file makes the test fail loudly. `kxtest::mehrzweckhalle()`, `kxtest::vendor(…)` and `kxtest::require(…)` do
that with restore instructions ([test-data.md](test-data.md)). Forbidden:

```rust
let Some(dir) = find_data() else { return };   // counts as passed and checks nothing
if !path.exists() { return; }
```

### 4.4 Temp and company folders

- Own folders only through `kxtest::Temp::new(tag)` or `kxtest::Projekt`. No own `copy_dir`, no hand-made
  `std::env::temp_dir().join(…)`. Hold the copy as `_p`, not `_`, or it is deleted at once. A helper that opens a
  `Workspace` returns the `Projekt` too: `fn open(tag) -> (Workspace, kxtest::Projekt)`.
- Company folder only through `CompanyDirHere::enter(dir)`, never `set_company_dir` (global, breaks parallel tests).
- Build large shared fixtures (e.g. the PLC library) once per test binary and only read them (`shared_firm()` in
  `plc.rs`). Creating files is expensive on Windows.
- `KXTEST_BEHALTEN=1` keeps the copies for inspection.

### 4.5 User profile

Tests never run with the real `APPDATA` and never touch the user's API keys. `cargo xtask check` gives every test
binary its own empty profile, a keychain in memory (`KLOXY_KEYRING=off`) and no API keys from the environment. Running
`cargo test` by hand, set both first:

```powershell
$env:APPDATA = "$env:TEMP\kx-profil-$PID"; New-Item -ItemType Directory -Force $env:APPDATA | Out-Null
$env:KLOXY_KEYRING = "off"
cargo test -p kxcore --test it zeichnen::zwischenablage
```

A running app for testing gets its own `APPDATA` and `WEBVIEW2_USER_DATA_FOLDER`.

### Everyday desktop replay

Use Windows, Node 24.4 or newer and a separate worktree. From `kloxy`, run the following in
a fresh PowerShell session. The development URL must point at the dedicated loopback server.
Leave port 15384 free. The usual development server can stay on port 1420.

```powershell
$env:TAURI_CONFIG = '{"build":{"devUrl":"http://127.0.0.1:15384"}}'
cargo build -p kxdesk --bin kloxy
if ($LASTEXITCODE -eq 0) { node desktop/dev/everyday.mjs }
```

The [desktop replay](../../kloxy/desktop/dev/everyday.mjs) starts two successive instances of
the debug application with a temporary copy of Mehrzweckhalle Nord, private settings,
WebView storage and an in-memory keyring. The test window comes to the front. The runner
uses the application's existing desktop commands and offline agent tools after the canvas loads.
It does not contact an AI provider or require a browser debugging port.

The first instance sends two wire gestures without waiting for the previous tool change.
It dispatches Escape from a ribbon button, checks two separate segments and undoes
each wire. It also places a station, two cards and a box. The test opens the sheet
menu returned by the core, clicks the rendered channel entry for E1 and verifies E1
and the unused E0 on the second launch. These are programmatic events in WebView.

The first instance adds a principle sheet and typical, places a contactor and field feeder on
an electrical sheet and wires both coil pins. It checks the proposal save guard, accepts the
proposal without overriding findings, undoes and redoes it, resolves the renamed terminal by
handle, numbers the strip and creates four lists. The second instance checks the saved sheet
count, devices and both terminal destinations. A failed assertion exits with an error.

For pointer input, terminal gap repair and independent reads of the saved EWF data, run
`cargo xtask check --crate kxcore --filter alltag::`. These tests complement the desktop
command replay. Neither test measures release performance.

## 5. Writing a test

- **One claim per test.** The name states it as a sentence in `snake_case`: `pasting_twice_offsets_the_second_copy`,
  not `test_paste_2`.
- **Ids, not positions and numbers.** Find devices through the model (tag, role) and keep working with ids
  (`select_ids`, `ElementId`). No fixed object positions ("object 154", "sym 76"), no guessed coordinates. Derive
  coordinates for mouse tests from the model (pin, device frame).
  ```rust
  let m = s.model(102);
  let q2 = m.devices.iter().find(|d| d.tag().trim_start_matches('-') == "102Q2").expect("contactor -102Q2");
  w.select_ids(102, [q2.symbol]);
  ```
- **Check the effect through operations.** What a change did is told by `Session::begin`/`changes` and `kxmodel::op`,
  not by comparing object counts.
- **Undo belongs to it.** A command that changes the project is one step, and after `edit.undo` the state is equal
  again (compare the sheet bytes).
- **Test the rejection.** For every command and AI tool also the rejected case, with its domain message.
- **AI tools** are called through the registry and the app's path (`run_logged`, or the helper `Fx` in
  `kxsdk/tests/it/tools/fx.rs`), not the inner function. Every tool has a test on Mehrzweckhalle Nord.
- **No `thread::sleep`.** Wait for a state, with a deadline. Many tests run at once under full load: a deadline only
  guards against hangs and is generous (AI tests: `ki::ANSWER_TIMEOUT`, 120 s), never a claim. Test time windows
  (e.g. arrow keys merging into one undo step) by setting the age (`Workspace::set_nudge_age`), never by relying on
  two calls coming quickly enough.
- **Messages in `assert!`** say what was expected and show the value: `assert!(r.ok, "{}", r.message)`.
- **Output is no check.** `println!` for measuring is fine but never replaces an `assert!`.

- **A reader of files from outside** (EWF, kloxy, later DXF and IFC) gets limits as named constants and an area
  `untrusted` with two kinds of tests. `limits.rs`: a file over each limit is refused with a message that names it, and
  crafted numbers and nesting give an error. `fuzz.rs`: `kxtest::fuzz` damages real files in a seeded way (cut, flipped,
  doubled, dropped, huge numbers, deep nesting, invalid UTF-8) and runs the reader on a thread of its own; a panic or a
  run over the time limit fails the test and names the saved input. A few hundred inputs run in the check, the long run
  is a deep probe (`tief_…`, `KXFUZZ_CASES` and `KXFUZZ_SEED` change it). A new reader is added to these files.

### Performance budget

The core commands (open, place, move, undo, follow-up, nets, save, PDF …) have a budget each, in one table
(`kxcore/tests/it/tempo/budget.rs`, debug build). During [final verification](../decisions/2026-12-18-performance-checks-at-final-verification.md),
`cargo xtask verify` runs the small `budget_` tests in isolation after functional tests, then the deep probes
including the 500-sheet column. A missed budget fails verification. Development checks and merges skip
these timing runs. The generated project is cached in `kloxy/target/tempo/`.
Change thresholds only in a commit explaining the reason. Keep the release hardware and desktop
measurements in [release measurements](../README.md#release-measurements).

## 6. Ratchets

Numbers that may only fall. If one rises, the check is red.

| What | Where | Counts |
|---|---|---|
| Raw access to EWF objects outside `kxewf` | `kxewf/tests/it/architektur/rohzugriffe.rs` | `raw_get`, `raw_nums` … and EWF terms (CLAUDE.md, "Code") |
| Silent skips in tests | `kxtest/tests/sperrklinke.rs`, `SILENT` | `else { return }`, `if !…exists() { return }` |
| Own `copy_dir` | there, `COPY_DIR` | `fn copy_dir` in test files |
| Global company folder | there, `COMPANY_GLOBAL` | `set_company_dir` in tests |
| Foreign data | there, `FOREIGN` | no external schematic paths or helpers in tests outside the EWF compatibility suite |
| Fixed waits | there, `tests_wait_for_state_instead_of_sleeping` | no `thread::sleep` calls in test files |
| References in comments | `tools/docs.mjs` | plan names, stages, docs paths and dates in comments: 0 |

A new file contains none of these patterns. Whoever lowers a limit writes the new number into the constant.

## 7. Check tool

- The entry point is always `cargo xtask check` (source `kloxy/xtask/src/check.rs`), locally and in CI. No
  own full run with `cargo test --workspace`: it runs sequentially, with the real profile and without the test data
  check.
- The runner starts test binaries in parallel, slowest first. Times per binary are in `target/check-times.json`.
- Before every test run it checks that the test data exists (`vendor/` with content, `Schema_A3`, Mehrzweckhalle).
  If it is missing: `cargo xtask testdata` ([test-data.md](test-data.md)), never adapt the tests.
- In a worktree, `vendor/` and `Schema_A3` link to the main folder. From the main checkout, remove a worktree only with
  `cargo xtask worktree remove <name>` (CLAUDE.md, "Git"). Close shells and tools using that folder first.
  If Git has already unregistered the worktree, inspect any remaining files before cleaning them up.
- The AI benchmark (`cargo xtask benchmark`) is no test. It costs money and runs only on request.

## Windows offline test package

Run `cargo xtask package` on Windows to build a debug distribution with embedded web assets.
Keep the printed SHA-256 identifier separately. Check the copy with
`cargo xtask package --verify "<directory>" --id <digest>`.
Use a trusted local checkout of `tools/desktop-install.ps1` with
`-Action Preview -Root <test-folder> -Package <directory> -Id <digest>`.
Repeat with Install, then Verify. Start the executable in the returned directory.
Use Rollback with the previous digest to reactivate the retained build.
The activation record only selects test binaries. It does not revert project files.
Use disposable projects and an isolated profile. A digest checks integrity and provides
no publisher signature. This procedure leaves clean-machine and release acceptance open.

### Concurrent Studio and CLI regression checks

From `kloxy/`, run `cargo test -p kxcli --test it studio_save` for both conflict boundaries.
The manifest test pauses the process at its approval prompt while Studio saves a wire edit.
The native batch test keeps Studio open across preview, stale approval, fresh publication
and undo. Both compare the source tree byte for byte. The training project, profile and
job directory belong to that test alone.

The regular installed CLI test checks the worker once. For the separate stress probe run
`cargo test -p kxcli --test it -- --ignored tief_worker_isolation`. Each of four pairs
starts two CLI processes. Every result must pass all eight checks. A pre-dispatch timeout
cannot count as cancellation by the host. Do not retry failed probes into a passing result.

Run `powershell -NoProfile -File tools/desktop-focus.test.ps1` on Windows to exercise
navigator replacement, duplicate sheet IDs and a wrong process without keyboard input.
Repeat the [packaged workflow](../reference/schema-verification.md#external-windows-workflow)
in a dedicated session for actual Tab delivery. Keep the original failure and the driver phase.

Public offline replays, including public variants named `unseen`, are development checks.
The CLI requires `mode=publicOffline`, explicit null acceptance and a false engineering release
flag. Keep independent cases and reviewer decisions outside these fixtures.

### Installed scripted replay

Run `node tools/package-replay.mjs "<package>" <digest> "<new-folder>"` to exercise the
installed CLI with a blank search path. The synthetic inputs include a 450 W pump.
The replay checks a failed edit, preview isolation, repeat execution, a renamed native
copy, revision comparison and a reviewed drawing proposal. Keep `replay.json` with the
disposable projects. Its output hashes identify observations from that run.
Keep the page-scoped `review.json` with it. The runner checks for a stale preview before
saving the approved scope as a private draft. The distribution command reports the CLI
version, embedded worker and contract before running the installed examples.

To exercise installation without keyboard automation, use a fresh output directory
and run `node tools/package-lifecycle.mjs "<previous>" <previous-id> "<candidate>" <id> "<output>"`.
Use an independently retained 0.1.0 test distribution and the 0.1.1 candidate.
The host rejects equal or reversed versions. It prepares an isolated profile, saves the prior H01 job, checks migration
preview and interrupted staging, then runs the installed SDK replay. Studio opens
a disposable copy through its benchmark entry point. The host checks rollback,
activation and a fresh offline install against the saved job. Keep delivery.json,
the SDK replay and the cold reopen report together. An isolated profile still
requires independent clean-account verification.

In a dedicated Windows desktop session with Studio closed, run
`tools/desktop-cycle.ps1 -Package <folder> -Id <digest> -PreviousPackage <prior-folder> -PreviousId <prior-digest>`.
Supply trusted package identities independently. The test uses a fresh directory,
executes the replay, opens its native delivery in Studio, checks keyboard navigation
and closes the disposable drawing. It compares CLI project summaries after rollback
and reactivation. Keep `cycle.json`, `Desktop/access.json` and `Desktop/Replay/replay.json`
together. Two builds of one version exercise activation only. A supported earlier
version, a clean standard account, human review and agent trials require separate evidence.
