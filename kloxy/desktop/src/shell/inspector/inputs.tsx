// Input boxes of the inspector: single-line text, multi-line text and numbers. Each commits on blur or Enter, Esc discards.

import { useEffect, useId, useRef, useState } from "react";
import { dragStart, dragValue, fmt, parseNumberInput, shownNumber } from "./inspectorLogic";

/** Text box: commits on blur or Enter, Esc discards. A reload does not overwrite anything while the user is typing.
 * `list` offers values to pick from while typing. */
export function TextBox({ value, onCommit, mono, placeholder, label, disabled, list }: { value: string; onCommit: (v: string) => void; mono?: boolean; placeholder?: string; label: string; disabled?: boolean; list?: string[] }) {
  const listId = useId();
  const [d, setD] = useState(value);
  const focus = useRef(false);
  const cancel = useRef(false);
  // the command belongs to the selection that was current on focus (blur can come after the selection changed)
  const commitRef = useRef(onCommit);
  if (!focus.current) commitRef.current = onCommit;
  useEffect(() => {
    if (!focus.current) setD(value);
  }, [value]);
  const input = (
    <input
      className={`sg-input${mono ? " sg-mono" : ""}`}
      list={list?.length ? listId : undefined}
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
  if (!list?.length) return input;
  return (
    <>
      {input}
      <datalist id={listId}>
        {list.map((t) => (
          <option key={t} value={t} />
        ))}
      </datalist>
    </>
  );
}

/** Number box with a short label inside; dragging the label changes the value (Shift = 10 times). */
export function NumBox({ prefix, value, onCommit, min = -1e6, max = 1e6, step = 1, decimals = 2, suffix, disabled, mixed, label }: { prefix: string; value: number; onCommit: (v: number) => void; min?: number; max?: number; step?: number; decimals?: number; suffix?: string; disabled?: boolean; mixed?: boolean; label: string }) {
  const shown = shownNumber(value, decimals, mixed);
  const [d, setD] = useState(shown);
  const focus = useRef(false);
  const cancel = useRef(false);
  const drag = useRef<{ x: number; v: number } | null>(null);
  // command and shown value belong to the selection that was current on focus or drag start
  const at = useRef({ commit: onCommit, shown });
  if (!focus.current && !drag.current) at.current = { commit: onCommit, shown };
  useEffect(() => {
    if (!focus.current && !drag.current) setD(shown);
  }, [shown]);
  const commit = (text: string) => {
    const v = parseNumberInput(text, decimals, min, max, at.current.shown);
    if (v !== null) at.current.commit(v);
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
          drag.current = { x: e.clientX, v: dragStart(value) };
        }}
        onPointerMove={(e) => {
          const g = drag.current;
          if (!g) return;
          setD(fmt(dragValue(g.v, e.clientX - g.x, step, e.shiftKey, min, max), decimals));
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

/** Multi-line text: commits on blur, Esc discards. */
export function TextArea({ value, onCommit, label }: { value: string; onCommit: (v: string) => void; label: string }) {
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
