# Swiss public planning cases · offline evaluation

Baseline product revision `6be877aaf`. The inputs and tests in this change use
[public baseline 1](../reference/schema-norms.md). The examples are synthetic, visible development
cases. The [H01 integrated replay](2026-12-21_checked-draft.md) is a different experiment.

## Inputs for a later model run

Use only the text in the selected row and a clean copy of the same starting project. Ask for a
planning preview. Do not provide expected rows, tests or another case's response to the model.
Record the first returned proposal before repair. No reference answer implies planner consent.

| Case | Request |
|---|---|
| heating | Erfasse H01 als gemischte Heizgruppe mit Wasser, einer verdrahteten Pumpe, Dreiwegmischer, verdrahtetem Vorlauffühler nach der Mischung und einem Rücklauffühler. Pumpenleistung und Ventilansteuerung sind noch offen. |
| ventilation | Für L01 brauche ich eine Lüftung mit Wärmerückgewinnung und Bypassklappe, je einer Klappe für Aussenluft und Fortluft, je einem verdrahteten Ventilator für Zuluft und Abluft sowie je einer Temperaturmessung für Zuluft und Abluft. |
| cooling | K01 ist ein Kaltwasserregister mit Durchgangsventil. Die Temperatur messen wir im Vorlauf und Rücklauf des Registers, beide Fühler sind verdrahtet. Den Antrieb wählen wir später. |
| rooms | Plane 24 Klassenzimmer unter R01. Die Räume sollen heizen, kühlen und lüften. Pro Raum soll CO₂ erfasst werden. Zimmer 07 bekommt ausdrücklich keine Kühlung. Weitere Zimmernummern sind noch offen. |
| combined | H02 versorgt das Heizregister der Zuluft L02 mit Heizwasser. Auf der Wasserseite gibt es eine Pumpe am Bus, das Registerventil und den Vorlauffühler. Auf der Luftseite sind ein verdrahteter Zuluftventilator und ein Fühler für die Lufttemperatur nach dem Register vorgesehen. Die Busadresse steht noch aus. |

## Independent comparison

For an actual model trial, freeze a separate review of the expected facts before running.
Compare by role, owner, medium and intent. Accept equivalent naming. Separately record invented
attributes, omissions, unnecessary questions, incorrectly merged objects and unsupported approvals.
Check original units and source locations. Report five public tasks as five tasks, even when
they have many assertions. A correct structured tool call cannot demonstrate extraction quality.

| Case | Expected objects in the structured preview | Key observation |
|---|---:|---|
| Heating | 5 | The pump power and the valve signal have no selected value. |
| Ventilation | 8 | Supply and extract fans are distinct. Both boundary dampers and the bypass remain. |
| Cooling | 4 | Outlet and inlet belong to the register circuit. |
| Rooms | 2 | One room type with quantity 24 and a named exception. Cooling remains requested at the type and false for room 07. |
| Combined | 7 | The water and air sensor belong to different systems. Pump communication is bus. |

## Execution

Run from `kloxy/` in an isolated worktree with the repository test data.
The [planning tests](../../kloxy/crates/kxcore/tests/it/ki/public_planning/mod.rs) start from the existing disposable
sample containing L01. They supply the structured readings directly to `engineering_planning`.
They neither send the text above to a provider nor generate full circuit drawings.

| Command | Result | Interpretation |
|---|---|---|
| `cargo xtask check --crate kxcore --filter ki::messlatte` | 7 passed, 0 failed | Existing offline agent reference paths and controls |
| `cargo xtask check --crate kxcore --filter ki::public_planning` | 2 passed, 0 failed | Five structured previews and two sheet profiles in two tests |

The five previews used 29 input rows, 26 distinct planning objects and 18 explicit field readings.
The tool preserved proposed values and locations and left the base revision unchanged. Each
malformed input (unknown parent or misplaced parent on a property row) was rejected.
The valve range check allows either exact preservation or explicit rejection of an unsupported
value. Mapping 2–10 V silently to 0–10 V fails the test.

The sheet planner reserved an occupied first number. With H01, H02 and the existing L01,
plant covers were 101, 200, 300 for Standard and 501, 550, 600 for Compact.
Replanning was deterministic. With an empty typical list, missing placement remained visible.
No claim is made about circuit completeness, physical wiring, AI first-pass accuracy, elapsed
design time, field acceptance or model cost. No live model or hardware comparison was run.
