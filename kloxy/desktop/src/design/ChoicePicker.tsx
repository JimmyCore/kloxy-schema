import { CaretDown, Check, MagnifyingGlass } from "@phosphor-icons/react";
import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

export interface Choice {
  id: string;
  label: string;
  hint?: string;
  group?: string;
  search?: string;
  selected: boolean;
  pick: () => void;
}

/** Shared menu for chat, agent profiles and settings. The popup escapes scroll containers and narrow dock panes. */
export function ChoicePicker({ label, value, items, className = "", disabled, searchable, footer, iconOnly }: {
  label: string; value: string; items: Choice[]; className?: string; disabled?: boolean;
  searchable?: boolean; footer?: ReactNode; iconOnly?: boolean;
}) {
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const keyboard = useRef(false);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const id = useId();
  const close = () => {
    setOpen(false);
    trigger.current?.focus({ preventScroll: true });
  };
  useLayoutEffect(() => {
    if (!open || !panel.current || !trigger.current) return;
    const popup = panel.current, button = trigger.current;
    const position = () => {
      const r = (iconOnly ? button.parentElement ?? button : button).getBoundingClientRect();
      const width = Math.min(window.innerWidth - 20, Math.max(r.width, searchable ? 320 : footer ? 288 : 224));
      const up = r.top > window.innerHeight - r.bottom;
      const room = up ? r.top : window.innerHeight - r.bottom;
      Object.assign(popup.style, {
        width: width + "px", left: Math.max(10, Math.min(r.left, window.innerWidth - width - 10)) + "px",
        maxHeight: Math.min(396, room - 16) + "px",
        top: up ? "auto" : r.bottom + 6 + "px", bottom: up ? window.innerHeight - r.top + 6 + "px" : "auto",
      });
    };
    position();
    const selected = popup.querySelector<HTMLElement>('[aria-checked="true"]');
    selected?.scrollIntoView({ block: "nearest" });
    const search = popup.querySelector<HTMLInputElement>("input[type=search]");
    const target = search ?? (keyboard.current ? selected ?? popup.querySelector("button") : popup);
    target?.focus({ preventScroll: true });
    const outside = (ev: Event) => {
      if (!popup.contains(ev.target as Node) && !button.contains(ev.target as Node)) {
        if (ev.type === "pointerdown" && document.activeElement instanceof HTMLInputElement && popup.contains(document.activeElement)) document.activeElement.blur();
        setOpen(false);
      }
    };
    const escape = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") { ev.stopPropagation(); ev.preventDefault(); close(); }
    };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("focusin", outside, true);
    window.addEventListener("keydown", escape, true);
    window.addEventListener("resize", position);
    window.addEventListener("scroll", outside, true);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("focusin", outside, true);
      window.removeEventListener("keydown", escape, true);
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", outside, true);
    };
  }, [open, searchable, iconOnly]);
  useEffect(() => { if (disabled) setOpen(false); }, [disabled]);
  const needle = query.trim().toLowerCase();
  const shown = open ? items.filter(x => !needle || [x.label, x.group, x.hint, x.search].join(" ").toLowerCase().includes(needle)) : [];
  return (
    <>
      <button type="button" ref={trigger} className={`sg-btn ac-trigger ${className}`} aria-label={label}
        title={`${label} · ${value}`} aria-haspopup="dialog" aria-expanded={open} aria-controls={open ? id : undefined}
        disabled={disabled} onClick={e => { keyboard.current = e.detail === 0; if (!open) setQuery(""); setOpen(!open); }}>
        {!iconOnly && <span>{value}</span>}<CaretDown size={iconOnly ? 12 : 10} weight="bold" aria-hidden />
      </button>
      {open && createPortal(
        <div className="sg-menu ac-popup" ref={panel} id={id} tabIndex={-1} role="dialog" aria-label={label}
          onMouseDown={e => e.stopPropagation()}
          onKeyDown={e => {
            e.stopPropagation();
            const buttons = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('[role=menuitemradio]')];
            if (!buttons.length || (e.target instanceof HTMLInputElement && e.target.type !== "search")) return;
            const index = buttons.indexOf(e.target as HTMLButtonElement);
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              const next = e.key === "ArrowDown" ? index + 1 : index <= 0 ? buttons.length - 1 : index - 1;
              buttons[next % buttons.length].focus();
            } else if (e.key === "Enter" && e.target instanceof HTMLInputElement) {
              e.preventDefault();
              buttons[0].click();
            }
          }}>
          {searchable ? (
            <label className="ac-search"><MagnifyingGlass size={15} />
              <input type="search" value={query} placeholder={label + " suchen …"} aria-label={label + " suchen"} onChange={e => setQuery(e.target.value)} />
            </label>
          ) : <div className="ac-caption">{label}</div>}
          <div role="menu" className="ac-options" aria-label={label}>
            {shown.map((x, i) => (
              <div key={x.id}>
                {x.group && shown[i - 1]?.group !== x.group && <div className="ac-caption">{x.group}</div>}
                <button type="button" role="menuitemradio" aria-checked={x.selected} title={x.search || x.label}
                  onClick={() => { close(); if (iconOnly || !x.selected) x.pick(); }}>
                  <span>{x.label}{x.hint && <small>{x.hint}</small>}</span>
                  {x.selected && <Check size={14} weight="bold" />}
                </button>
              </div>
            ))}
            {!shown.length && <div className="ac-caption">Keine Treffer</div>}
          </div>
          {footer && <div className="ac-foot" onClick={e => { if ((e.target as Element).closest("button")) close(); }}>{footer}</div>}
        </div>, document.body)}
    </>
  );
}
