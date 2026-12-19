# Drawing performance on Windows, 2026-12-19

The baseline is `3ffa0717` with the drawing replay added. Measurements use the same generated project
copies and release profile for both revisions. This Windows machine has an Intel Core Ultra 7 255U
and 31.4 GiB of RAM. It is a proxy for the proposed four-core, 16 GB office machine.

## Drawing replay

Run from `kloxy` with the [isolated profile](../guides/testing.md). Set `KX_DRAW_SIZE` to 53, 173 or 500
and run `cargo test --release -p kxcore --test it -- --ignored drawing_cache_replay --nocapture --test-threads=1`.
The generator adds complete plants, so the middle project has 175 sheets. It is distinct from the
173-sheet reference. Each process opens a native copy followed by its linked EWF copy, requests the
drawing of each page, then checks the original encoded picture after eviction and repeats a cached
lookup 1,000 times. The scan excludes open, rasterisation and UI transfer. It includes building draw lists.

The initial comparison below uses the second process per size, after fixture creation, for each build.
Peak working set is the maximum reported by the Windows test process sampled every 50 ms across both
formats. These are single observations, without an agent. They are useful for locating bottlenecks.
They do not establish machine-independent limits.

| Sheets | KXS scan ms before → after | EWF scan ms before → after | Retained lists before → after | Peak working set MiB before → after |
|---:|---:|---:|---:|---:|
| 53 | 76.8 → 52.8 | 70.6 → 37.0 | 53 → 16 | 41.2 → 35.8 |
| 175 | 705.5 → 172.8 | 582.7 → 124.3 | 175 → 16 | 67.3 → 46.9 |
| 500 | 4221.0 → 422.9 | 3921.2 → 371.1 | 500 → 16 | 134.1 → 74.8 |

The first optimisation bounds drawing and hit-grid retention together. Reused geometry skips the PLC
screen hints and cabinet views only fetch a device register for sheets with a relevant housing.
The 500-sheet KXS hot loop fell from 3454 ms to 17.9 microseconds. That loop measures the cache
lookup alone. Editing, encoding and rendering require additional work.

## View retention

In a synthetic loader scan with a stub transport and 500 pages of 1,000 drawing items each, 12 pages
remained resident instead of 500. The normal policy allows 12 pages or 12 MiB of encoded input,
whichever is reached first, with exceptions for visible pages and a newly requested navigation target.
Encoded size is a proxy for decoded heap use. A hidden sheet pane releases its page data, simulation
groups and raster surfaces. Returning to the pane requires reloading visible pages.
The active base raster cache allows 24 million pixels, down from 48 million. The simulation layer
allows 12 million. Large pages use vector drawing. At four bytes per pixel these two caches together
allow about 137 MiB, excluding viewport buffers and browser overhead.

## Desktop replay

Release executable SHA-256 `5F47C8ADBCFA3CF30AF0B803F4902333F5A9F2709263EE214F5258CC35C0F954`.
Windows balanced power plan, Intel integrated graphics, 14 hardware threads. Vite production build
and `cargo build --release -p kxdesk --features tauri/custom-protocol`. Three runs of
[the desktop sampler](../../kloxy/tools/desktop-profile.ps1) with the 53-sheet native project and
fresh profiles, 1280 × 752 viewport. Each run sampled seven processes. The built-in desktop replay
preloads all sheets, so it exercises the renderer and IPC but bypasses normal decoded-page eviction.
Input to pixels is the application's overlay timer, excluding monitor scanout.

| Run | Open ms | Hover p95 ms (300 events) | Drag commit ms | Scroll FPS cold / warm | CPU seconds | Peak private MiB | Read / written MB |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 206 | 2.9 | 21.7 | 60 / 60 | 14.28 | 624.6 | 64.1 / 31.1 |
| 2 | 231 | 2.6 | 17.4 | 60 / 60 | 14.38 | 637.5 | 64.1 / 31.1 |
| 3 | 178 | 2.8 | 16.1 | 60 / 60 | 13.84 | 667.1 | 64.2 / 31.8 |

No scroll frames reported a blank sheet. Warm frame intervals were 16.9 ms at p95 in all runs.
GPU time and energy counters were unavailable. Short-lived children can escape process sampling.
The desktop memory values sum sampled private bytes across the app tree. The core table uses a
different counter and workload.

## Idle and command timings

Use the same sampler with `-IdleSeconds 60` and a generated native 175-sheet copy. It launches a
normal isolated instance without replay actions, allows 20 seconds for startup and subtracts the
first process counters. The three captures took 60.5 to 60.8 seconds. CPU is a fraction of total
machine capacity. The sampler observes the app tree and cannot prove individual model or frame counts.
It does not inspect whether the application displayed the expected page.

| Run | Processes observed | CPU seconds | Machine CPU | Peak private MiB | Read / written MB |
|---|---:|---:|---:|---:|---:|
| 1 | 7 | 1.13 | 0.133% | 353.7 | 2.2 / 2.3 |
| 2 | 9 | 6.31 | 0.742% | 402.4 | 12.4 / 2.4 |
| 3 | 7 | 1.09 | 0.129% | 356.2 | 11.8 / 2.3 |

After reusing the device register for read-only reports, three further 500-sheet drawing replays
gave median scan times of 483.3 ms (KXS) and 395.1 ms (EWF), with a median peak working set of
74.6 MiB and 16 retained lists per format. Opening the existing native and linked copies took
381 and 469 ms respectively at the median. Initial EWF conversion is a separate operation.

For the same release build run the ignored `budget_commands_stay` test on 53 sheets. Raw milliseconds
below are one baseline and the median of three final run statistics. Calibration factors ranged from
1.55 to 2.05 in the final runs versus 1.0 at baseline. No budgets were changed. Small samples and
different machine load limit attribution, especially for file operations.

| Operation | Samples per run | Baseline median / p95 | Final median / p95 |
|---|---:|---:|---:|
| Navigator, findings, I/O | 5 | 87.1 / 104.1 | 10.6 / 14.6 |
| Follow-up | 5 | 60.7 / 79.0 | 38.8 / 47.5 |
| Place kit | 5 | 84.5 / 134.5 | 62.5 / 74.7 |
| Drag release | 5 | 17.6 / 19.0 | 9.6 / 15.2 |
| Pointer move in replay | 208 | 0.5 / 1.4 | <0.1 / 0.3 |
| Button release in replay | 4 | 35.8 / 37.3 | 49.9 / 54.3 |
| EWF conversion | 2 | 587.7 / 587.7 | 693.5 / 693.5 |
| EWF write-back | 2 | 186.8 / 186.8 | 289.1 / 289.1 |

Follow-up remains above the 16 ms target. Recheck the slower button releases, conversion and write-back
under matched machine load. This does not cover the reference laptop, offline agent bursts, repeated
open/close, sustained undo, or input latency during saves.
