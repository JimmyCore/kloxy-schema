// Kleine Bausteine für Einstellungen: Schalterreihe, Ankreuzfeld und der Stand der Einstellungen mit Nachführen.
// Gemeinsam für das Einstellungsfenster und das Raster-Menü der Statusleiste.

import { useEffect, useState, type ReactNode } from "react";
import { changeSettings, getSettings, onSettings } from "../commands/settings";
import type { Settings, SettingsPatch } from "./ipc";

/** Auswahl aus wenigen Werten als Reihe von Schaltern. */
export function Seg<T extends string | number>({ value, options, onChange, label, disabled }: { value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; label: string; disabled?: boolean }) {
  return (
    <div className="sg-seg" role="group" aria-label={label}>
      {options.map((o) => (
        <span key={String(o.value)} role="button" tabIndex={disabled ? -1 : 0} className={`sg-toggle${o.value === value ? " is-on" : ""}`} aria-pressed={o.value === value} aria-disabled={disabled || undefined} onClick={() => !disabled && onChange(o.value)} onKeyDown={(e) => !disabled && (e.key === "Enter" || e.key === " ") && (e.preventDefault(), onChange(o.value))}>
          {o.label}
        </span>
      ))}
    </div>
  );
}

export const Check = ({ checked, onChange, children, hint }: { checked: boolean; onChange: (v: boolean) => void; children: ReactNode; hint?: string }) => (
  <label className="sg-check" title={hint}>
    <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
    <span>{children}</span>
  </label>
);

/** Einstellungen des Kerns mit Nachführen bei jeder Änderung. */
export function useSettings(): [Settings | null, (p: SettingsPatch) => void, string] {
  const [s, setS] = useState<Settings | null>(getSettings());
  const [err, setErr] = useState("");
  useEffect(() => {
    setS(getSettings());
    return onSettings(() => setS(getSettings()));
  }, []);
  const change = (p: SettingsPatch) => {
    setErr("");
    changeSettings(p).catch((e) => setErr(String(e instanceof Error ? e.message : e)));
  };
  return [s, change, err];
}
