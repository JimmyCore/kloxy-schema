// Inspektor der Auswahl (rechte Spalte). Die Abschnitte kommen aus dem Kern (`kxcore::inspector::inspect_full`), jede
// Änderung ist ein Befehl mit Argument und damit ein Rückgängig-Schritt. Wie im alten Programm: Kopf mit Art und Name,
// dann je nach Auswahl Ausrichten, Gerät, Anschlüsse, Kontaktspiegel, Verweise, Geometrie, Text, Position, Grösse,
// Darstellung. Ohne Auswahl zeigt eine Zeile das Blatt mit dem Weg zu seinen Eigenschaften.

import { CaretDown, CaretRight, Copy, Sliders, TextAlignCenter, TextAlignLeft, TextAlignRight, Trash } from "@phosphor-icons/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { command, execKernel, runCommand } from "../commands/registry";
import { structure, type InspectDetail, type InspectFull, type PageProps } from "../plant/ipc_structure";
import { useUi } from "../state";
import { showSymbol } from "../plant/DeviceTree";
import { CmdIcon } from "./icons";
import { openPageProps } from "../plant/StructurePanels";

// ---------------------------------------------------------------- Eingabefelder

/** Textfeld: übernimmt beim Verlassen oder mit Enter, Esc verwirft. Ein Neuladen überschreibt nichts, solange man tippt. */
function TextBox({ value, onCommit, mono, placeholder, label, disabled }: { value: string; onCommit: (v: string) => void; mono?: boolean; placeholder?: string; label: string; disabled?: boolean }) {
  const [d, setD] = useState(value);
  const focus = useRef(false);
  const cancel = useRef(false);
  // der Befehl gehört zur Auswahl, die beim Fokussieren galt (Blur kann nach einem Auswahlwechsel kommen)
  const commitRef = useRef(onCommit);
  if (!focus.current) commitRef.current = onCommit;
  useEffect(() => {
    if (!focus.current) setD(value);
  }, [value]);
  return (
    <input
      className={`sg-input${mono ? " sg-mono" : ""}`}
      value={d}
      disabled={disabled}
      spellCheck={false}
      placeholder={placeholder}
      aria-label={label}
      onFocus={() => {
        commitRef.current = onCommit;
        focus.current = true;
      }}
      onChange={(e) => setD(e.target.value)}
      onBlur={() => {
        focus.current = false;
        if (cancel.current) {
          cancel.current = false;
          setD(value);
        } else if (d !== value) commitRef.current(d);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        else if (e.key === "Escape") {
          cancel.current = true;
          e.currentTarget.blur();
        }
      }}
    />
  );
}

const fmt = (v: number, decimals: number) => {
  const s = (Math.round(v * 10 ** decimals) / 10 ** decimals).toFixed(decimals);
  return (s.includes(".") ? s.replace(/0+$/, "").replace(/\.$/, "") : s).replace(/^-0$/, "0");
};

/** Zahlenfeld mit kurzer Beschriftung im Feld; Ziehen an der Beschriftung ändert den Wert (Umschalt = 10-fach). */
function NumBox({ prefix, value, onCommit, min = -1e6, max = 1e6, step = 1, decimals = 2, suffix, disabled, mixed, label }: { prefix: string; value: number; onCommit: (v: number) => void; min?: number; max?: number; step?: number; decimals?: number; suffix?: string; disabled?: boolean; mixed?: boolean; label: string }) {
  const shown = mixed ? "" : fmt(value, decimals);
  const [d, setD] = useState(shown);
  const focus = useRef(false);
  const cancel = useRef(false);
  const drag = useRef<{ x: number; v: number } | null>(null);
  // Befehl und Anzeigewert gehören zur Auswahl, die beim Fokussieren oder Ziehen galt
  const at = useRef({ commit: onCommit, shown });
  if (!focus.current && !drag.current) at.current = { commit: onCommit, shown };
  useEffect(() => {
    if (!focus.current && !drag.current) setD(shown);
  }, [shown]);
  const commit = (text: string) => {
    const v = parseFloat(text.trim().replace(",", "."));
    if (Number.isFinite(v) && fmt(v, decimals) !== at.current.shown) at.current.commit(Math.min(max, Math.max(min, v)));
    else setD(shown);
  };
  return (
    <div className="sg-input" style={{ padding: 0, opacity: disabled ? 0.55 : 1 }}>
      {prefix ? <span
        className="sg-mono sg-muted"
        style={{ width: 24, textAlign: "center", flex: "none", cursor: disabled || !prefix ? "default" : "ew-resize", userSelect: "none", touchAction: "none" }}
        onPointerDown={(e) => {
          if (disabled || !prefix) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          at.current = { commit: onCommit, shown };
          drag.current = { x: e.clientX, v: Number.isFinite(value) ? value : 0 };
        }}
        onPointerMove={(e) => {
          const g = drag.current;
          if (!g) return;
          const v = Math.min(max, Math.max(min, g.v + (e.clientX - g.x) * step * (e.shiftKey ? 10 : 1)));
          setD(fmt(v, decimals));
        }}
        onPointerUp={() => {
          if (drag.current) {
            drag.current = null;
            commit(d);
          }
        }}
      >
        {prefix}
      </span> : null}
      <input
        className="sg-mono"
        style={{ flex: 1, minWidth: 0, border: 0, outline: 0, background: "transparent", color: "inherit", font: "inherit", height: "100%", padding: prefix ? 0 : "0 0 0 6px" }}
        value={d}
        disabled={disabled}
        placeholder={mixed ? "Gemischt" : ""}
        aria-label={label}
        onFocus={() => {
          at.current = { commit: onCommit, shown };
          focus.current = true;
        }}
        onChange={(e) => setD(e.target.value)}
        onBlur={() => {
          focus.current = false;
          if (cancel.current) {
            cancel.current = false;
            setD(shown);
          } else commit(d);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") e.currentTarget.blur();
          else if (e.key === "Escape") {
            cancel.current = true;
            e.currentTarget.blur();
          }
        }}
      />
      {suffix && <span className="unit" style={{ paddingRight: 6 }}>{suffix}</span>}
    </div>
  );
}

const Field = ({ label, tip, top, mono, children }: { label: string; tip?: string; top?: boolean; mono?: boolean; children: ReactNode }) => (
  <div className={`sg-field${top ? " is-top" : ""}`}>
    <label title={tip} className={mono ? "sg-mono sg-muted" : undefined}>{label}</label>
    {children}
  </div>
);

/** Zwei Werte in der Feldspalte (Position X/Y, Grösse B/H); ein einzelner Wert nimmt die linke Hälfte. */
const Pair = ({ label, tip, mono, children }: { label: string; tip?: string; mono?: boolean; children: ReactNode }) => (
  <Field label={label} tip={tip} mono={mono}>
    <div className="sg-pair">{children}</div>
  </Field>
);

/** Schalterreihe aus Symbolen (Ausrichten, Textausrichtung). */
const IconSeg = ({ label, items }: { label: string; items: { key: string | number; tip: string; icon: ReactNode; on?: boolean; off?: boolean; run: () => void }[] }) => (
  <div className="sg-seg is-icons" role="group" aria-label={label}>
    {items.map((it) => (
      <span key={it.key} role="button" tabIndex={it.off ? -1 : 0} className={`sg-toggle${it.on ? " is-on" : ""}`} title={it.tip} aria-label={it.tip} aria-pressed={it.on} aria-disabled={it.off} onClick={() => !it.off && it.run()}>
        {it.icon}
      </span>
    ))}
  </div>
);

const ReadRow = ({ label, value, mono }: { label: string; value: string; mono?: boolean }) => (
  <div className="sg-field">
    <label>{label}</label>
    <span className={mono ? "sg-mono" : ""} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", userSelect: "text" }} title={value}>{value}</span>
  </div>
);

/** Eingeklappte Abschnitte merkt sich die Spalte über die Auswahl hinaus. */
const closed = new Set<string>(["mirror", "links"]);

function Sec({ id, title, count, children }: { id: string; title: string; count?: number | string; children: ReactNode }) {
  const [, bump] = useState(0);
  const open = !closed.has(id);
  const Caret = open ? CaretDown : CaretRight;
  return (
    <div className="sg-isec">
      <div
        role="button"
        tabIndex={0}
        aria-expanded={open}
        className="sg-isec-head"
        title={open ? "Einklappen" : "Aufklappen"}
        onClick={() => {
          if (!closed.delete(id)) closed.add(id);
          bump((n) => n + 1);
        }}
      >
        <span className="t">{title}</span>
        <span className="ln" />
        {count !== undefined && <span className="n sg-mono">{count}</span>}
        <Caret size={12} className="c" aria-hidden="true" />
      </div>
      {open && <div className="sg-isec-body">{children}</div>}
    </div>
  );
}

const run = (id: string, arg: string) => void execKernel(id, arg);

/** Auswahl-Signatur (`obj=<ids>;seite=N`): der Kern lehnt den Befehl ab, wenn die Auswahl inzwischen eine andere ist. */
const selSig = (d: { page: number; sel: number[] }) => `obj=${[...d.sel].sort((a, b) => a - b).join(",")};seite=${d.page}`;

// ---------------------------------------------------------------- Abschnitte

function Arrange({ units }: { units: number }) {
  const item = (id: string, off = false) => ({ key: id, tip: `${command(id).label}${off ? " (ab 3 Objekten)" : ""}`, icon: <CmdIcon id={id} />, off, run: () => runCommand(id) });
  return (
    <Sec id="arrange" title="Ausrichten">
      <Field label="Bündig">
        <IconSeg label="Bündig" items={["align.left", "align.hcenter", "align.right", "align.top", "align.vcenter", "align.bottom"].map((id) => item(id))} />
      </Field>
      <Field label="Verteilen">
        <IconSeg label="Verteilen" items={["align.hdist", "align.vdist"].map((id) => item(id, units < 3))} />
      </Field>
    </Sec>
  );
}

function DeviceSections({ d, page }: { d: NonNullable<InspectDetail["device"]>; page: number }) {
  return (
    <>
      <Sec id="device" title="Gerät">
        {d.fields.map((f) => (
          <Field key={f.obj} label={f.label} tip={f.label === "Kennzeichen" ? "z. B. -K1" : f.label === "Ort" ? "z. B. +E2" : undefined}>
            <TextBox label={f.label} mono={["Kennzeichen", "Ort", "Verweislage"].includes(f.label)} value={f.text.replace(/\n/g, f.label === "Kennzeichen" ? " " : "\n")} onCommit={(v) => run("obj.text", `${f.obj};seite=${page}\n${v}`)} />
          </Field>
        ))}
        {d.project && (
          <Field label="Artikel" tip="Artikeltyp aus dem Artikelstamm">
            <TextBox label="Artikel" mono value={d.typ} placeholder="kein Artikel" onCommit={(v) => run("dev.type", `typ=${v.trim()}`)} />
          </Field>
        )}
        {d.lage && <ReadRow label="Lage" value={d.lage} mono />}
        {d.coil && ("Ok" in d.coil ? <ReadRow label="Spule" value={d.coil.Ok} mono /> : <ReadRow label="Spule" value="keine" />)}
      </Sec>
      {d.pins.length > 0 && (
        <Sec id="pins" title="Anschlüsse" count={d.pins.length}>
          {d.pins
            .map((p, i) => ({ p, i }))
            .filter(({ i }) => i % 2 === 0)
            .map(({ i }) => (
              <Pair key={d.pins[i].obj} label={i + 1 < d.pins.length ? `${i + 1}, ${i + 2}` : `${i + 1}`} tip="Anschlussnummern in Symbolreihenfolge">
                {d.pins.slice(i, i + 2).map((p, k) => (
                  <TextBox key={p.obj} label={`Anschluss ${i + k + 1}`} mono placeholder={String(i + k + 1)} value={p.text} onCommit={(v) => run("obj.text", `${p.obj};seite=${page}\n${v}`)} />
                ))}
              </Pair>
            ))}
        </Sec>
      )}
      {d.slots.length > 0 && (
        <Sec id="mirror" title="Kontaktspiegel" count={d.slots.length}>
          {d.slots.map(([k, t], i) => (
            <ReadRow key={i} label={k} value={t} mono />
          ))}
        </Sec>
      )}
      {d.links.length > 0 && (
        <Sec id="links" title="Verweise" count={d.links.length}>
          {d.links.map((l, i) => (
            <div key={i} role="button" className="sg-row" title={`Springen: ${l.label}`} onClick={() => void showSymbol(l.page, l.sym)}>
              <span className="label sg-mono">→ {l.label}</span>
            </div>
          ))}
        </Sec>
      )}
    </>
  );
}

const JUST: { v: number; Icon: typeof TextAlignLeft; tip: string }[] = [
  { v: 0, Icon: TextAlignLeft, tip: "Linksbündig" },
  { v: 1, Icon: TextAlignCenter, tip: "Zentriert" },
  { v: 2, Icon: TextAlignRight, tip: "Rechtsbündig" },
];

function Swatches({ colors, current, onPick, label }: { colors: [string, string, string][]; current: string | null; onPick: (code: string) => void; label: string }) {
  return (
    <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }} role="group" aria-label={label}>
      {colors.map(([code, name, hex]) => (
        <button key={code} type="button" title={name} aria-label={name} aria-pressed={current === code} onClick={() => onPick(code)} style={{ width: 18, height: 18, padding: 0, borderRadius: 3, background: hex, border: current === code ? "2px solid var(--ink)" : "1px solid var(--line-strong)", outline: current === code ? "1px solid var(--surface-1)" : "none", outlineOffset: -3 }} />
      ))}
    </div>
  );
}

function Sections({ d }: { d: InspectDetail }) {
  const wireOnly = d.kind === "wire";
  const dev = d.device;
  const sd = d.stroke;
  const pointPos = d.point;
  const bb = d.bbox;
  const x = pointPos ? pointPos[0] : bb ? bb[0] : 0;
  const y = pointPos ? pointPos[1] : bb ? bb[1] : 0;
  const setPos = (nx?: number, ny?: number) => {
    if (!bb) return;
    // die Kommandozeile setzt die linke untere Ecke des Umrisses; bei einem Punkt zählt sein Mittelpunkt
    const ox = pointPos ? bb[0] - pointPos[0] : 0;
    const oy = pointPos ? bb[1] - pointPos[1] : 0;
    const parts = [nx !== undefined ? `x=${fmt(nx + ox, 4)}` : "", ny !== undefined ? `y=${fmt(ny + oy, 4)}` : ""].filter(Boolean);
    run("obj.pos", [selSig(d), ...parts].join(";"));
  };
  return (
    <>
      {d.units >= 2 && !wireOnly && <Arrange units={d.units} />}
      {dev && <DeviceSections d={dev} page={d.page} />}
      {d.line && (
        <Sec id="geometry" title="Geometrie">
          <Pair label="Anfang">
            <NumBox prefix="X" label="X1" value={d.line.line[0]} disabled onCommit={() => undefined} />
            <NumBox prefix="Y" label="Y1" value={d.line.line[1]} disabled onCommit={() => undefined} />
          </Pair>
          <Pair label="Ende">
            <NumBox prefix="X" label="X2" value={d.line.line[2]} disabled onCommit={() => undefined} />
            <NumBox prefix="Y" label="Y2" value={d.line.line[3]} disabled onCommit={() => undefined} />
          </Pair>
          <Pair label="Strecke" tip="Länge und Winkel">
            <NumBox prefix="L" label="Länge" value={d.line.length} suffix="pt" decimals={1} disabled onCommit={() => undefined} />
            <NumBox prefix="∠" label="Winkel" value={d.line.angle} suffix="°" decimals={1} disabled onCommit={() => undefined} />
          </Pair>
        </Sec>
      )}
      {d.text && (
        <Sec id="text" title="Text">
          <Field label="Inhalt" top>
            <TextArea label="Text" value={d.text.text} onCommit={(v) => run("obj.text", `${d.text!.obj};seite=${d.page}\n${v}`)} />
          </Field>
          <Pair label="Grösse" tip="Schriftgrösse">
            <NumBox prefix="" label="Schriftgrösse" value={d.text.size} min={4} max={72} step={0.25} decimals={1} suffix="pt" onCommit={(v) => run("obj.style", `${selSig(d)};attr=tsize;wert=${fmt(v, 2)}`)} />
          </Pair>
          <Field label="Ausrichtung">
            <IconSeg label="Textausrichtung" items={JUST.map(({ v, Icon, tip }) => ({ key: v, tip, icon: <Icon size={16} />, on: d.text!.just === v, run: () => run("obj.style", `${selSig(d)};attr=tjust;wert=${v}`) }))} />
          </Field>
        </Sec>
      )}
      {!d.line && !wireOnly && bb && (
        <Sec id="position" title="Lage">
          <Pair label="Position">
            <NumBox prefix="X" label="X" value={x} onCommit={(v) => setPos(v, undefined)} />
            <NumBox prefix="Y" label="Y" value={y} onCommit={(v) => setPos(undefined, v)} />
          </Pair>
          {d.kind !== "point" &&
            (d.rect ? (
              <Pair label="Grösse">
                <NumBox prefix="B" label="Breite" value={d.rect[1][2]} min={1} onCommit={(v) => run("obj.size", `obj=${d.rect![0]};seite=${d.page};b=${fmt(v, 4)}`)} />
                <NumBox prefix="H" label="Höhe" value={d.rect[1][3]} min={1} onCommit={(v) => run("obj.size", `obj=${d.rect![0]};seite=${d.page};h=${fmt(v, 4)}`)} />
              </Pair>
            ) : (
              <Pair label="Grösse">
                <NumBox prefix="B" label="Breite" value={bb[2] - bb[0]} disabled onCommit={() => undefined} />
                <NumBox prefix="H" label="Höhe" value={bb[3] - bb[1]} disabled onCommit={() => undefined} />
              </Pair>
            ))}
        </Sec>
      )}
      {sd && (
        <Sec id="stroke" title="Darstellung">
          <Pair label="Stärke" tip="Linienstärke">
            <NumBox prefix="" label="Linienstärke" value={sd.lsize ?? 1} mixed={sd.lsize === null} min={0.25} max={10} step={0.05} decimals={2} suffix="pt" onCommit={(v) => run("obj.style", `${selSig(d)};attr=lsize;wert=${fmt(v, 2)}`)} />
          </Pair>
          <Field label="Linientyp">
            <select className="sg-input" aria-label="Linientyp" value={sd.lkind ?? ""} onChange={(e) => e.target.value && run("obj.style", `${selSig(d)};attr=lkind;wert=${e.target.value}`)}>
              {sd.lkind === null && <option value="">Gemischt</option>}
              {sd.lkind !== null && !d.palette.dashes.some((x) => x[0] === sd.lkind) && <option value={sd.lkind}>Eigener Typ</option>}
              {d.palette.dashes.map(([code, name]) => (
                <option key={code} value={code}>{name}</option>
              ))}
            </select>
          </Field>
          <Field label="Farbe" tip="Aderfarbe / Linienfarbe">
            <Swatches label="Linienfarbe" colors={d.palette.colors} current={sd.lcolor} onPick={(c) => run("obj.style", `${selSig(d)};attr=lcolor;wert=${c}`)} />
          </Field>
          {sd.fill && (
            <>
              <Field label="Füllung">
                <div className="sg-seg" role="group" aria-label="Füllung">
                  {([["Keine", 0], ["Weiss", 8], ["Farbe", 1]] as const).map(([name, v]) => {
                    const on = v === 1 ? sd.fkind !== null && sd.fkind !== 0 && sd.fkind !== 8 : sd.fkind === v;
                    return (
                      <span key={v} role="button" className={`sg-toggle${on ? " is-on" : ""}`} aria-pressed={on} onClick={() => run("obj.style", `${selSig(d)};attr=fkind;wert=${v}`)}>
                        {name}
                      </span>
                    );
                  })}
                </div>
              </Field>
              {sd.fkind !== null && sd.fkind !== 0 && sd.fkind !== 8 && (
                <Field label="Füllfarbe">
                  <Swatches label="Füllfarbe" colors={d.palette.colors} current={sd.fcolor} onPick={(c) => run("obj.style", `${selSig(d)};attr=fcolor;wert=${c}`)} />
                </Field>
              )}
            </>
          )}
        </Sec>
      )}
    </>
  );
}

/** Mehrzeiliger Text: übernimmt beim Verlassen, Esc verwirft. */
function TextArea({ value, onCommit, label }: { value: string; onCommit: (v: string) => void; label: string }) {
  const [d, setD] = useState(value);
  const focus = useRef(false);
  const cancel = useRef(false);
  const commitRef = useRef(onCommit);
  if (!focus.current) commitRef.current = onCommit;
  useEffect(() => {
    if (!focus.current) setD(value);
  }, [value]);
  return (
    <textarea
      className="sg-input"
      style={{ height: 60, padding: "5px 6px", resize: "none", display: "block", width: "100%", font: "inherit" }}
      value={d}
      rows={2}
      aria-label={label}
      spellCheck={false}
      onFocus={() => {
        commitRef.current = onCommit;
        focus.current = true;
      }}
      onChange={(e) => setD(e.target.value)}
      onBlur={() => {
        focus.current = false;
        if (cancel.current) {
          cancel.current = false;
          setD(value);
        } else if (d !== value) commitRef.current(d);
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          cancel.current = true;
          e.currentTarget.blur();
        }
      }}
    />
  );
}

// ---------------------------------------------------------------- Rahmen

/** Ohne Auswahl: eine Zeile zum Blatt, mit dem Weg zu den Eigenschaften (Titel, Anlage, Ort, Index, Blattart). */
function SheetBar() {
  const page = useUi((s) => s.page || s.pages[0]?.num || 0);
  const title = useUi((s) => s.pages.find((p) => p.num === (s.page || s.pages[0]?.num))?.title ?? "");
  const message = useUi((s) => s.message);
  const [props, setProps] = useState<PageProps | null>(null);
  useEffect(() => {
    if (!page) return setProps(null);
    let alive = true;
    void structure.pageProps(page).then((p) => alive && setProps(p)).catch(() => alive && setProps(null));
    return () => {
      alive = false;
    };
  }, [page, title, message]);
  if (!page) return null;
  const where = props ? [props.anl && `=${props.anl}`, props.ort && `+${props.ort}`].filter(Boolean).join(" ") : "";
  return (
    <div className="sg-ins-head is-two">
      <div className="t">
        <b>Blatt {page}</b>
        <span className="what" title={title}>{[title, where].filter(Boolean).join(", ")}</span>
      </div>
      <span className="acts">
        <button type="button" className="sg-btn sg-btn--icon" title="Blatteigenschaften" aria-label="Blatteigenschaften" onClick={() => openPageProps(page)}>
          <Sliders size={16} />
        </button>
      </span>
    </div>
  );
}

export function Inspector() {
  const sel = useUi((s) => s.selection);
  const units = useUi((s) => s.selectionUnits) || sel;
  const selPage = useUi((s) => s.selectionPage);
  const message = useUi((s) => s.message);
  const open = useUi((s) => s.pages.length > 0);
  const [info, setInfo] = useState<InspectFull | null>(null);
  useEffect(() => {
    if (sel === 0) {
      setInfo(null);
      return;
    }
    let alive = true;
    void structure
      .inspect()
      .then((i) => alive && setInfo(i))
      .catch(() => alive && setInfo(null));
    return () => {
      alive = false;
    };
  }, [sel, selPage, message]);
  if (!open) return null;
  if (sel === 0) return <SheetBar />;
  const d = info?.detail ?? null;
  const dev = d?.device;
  return (
    <div className="sg-insp">
      <div className="sg-ins-head is-two is-sticky">
        <div className="t">
          <b className={dev ? "sg-mono" : ""} title={d?.title}>{d?.title ?? `${units} ${units === 1 ? "Objekt" : "Objekte"}`}</b>
          <span className="what" title={d?.sub || undefined}>{[...(d?.sub ?? "").split(",").map((s) => s.trim()), `Blatt ${selPage}`].filter(Boolean).join(", ")}</span>
        </div>
        <span className="acts">
          <button type="button" className="sg-btn sg-btn--icon" title="Duplizieren (Strg+D)" aria-label="Duplizieren" onClick={() => runCommand("mod.copy")}>
            <Copy size={16} />
          </button>
          <button type="button" className="sg-btn sg-btn--icon" title="Löschen (Entf)" aria-label="Löschen" onClick={() => runCommand("mod.delete")}>
            <Trash size={16} />
          </button>
        </span>
      </div>
      {d && <Sections d={d} />}
    </div>
  );
}
