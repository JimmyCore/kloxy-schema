// The signed-in person in the title bar: initials in a small square; a click shows name, roles and "Benutzer wechseln".

import { useEffect, useRef, useState } from "react";
import { openSettings } from "../settings/openSettings";
import { useUi } from "../state";
import { switchUser } from "./session";
import { badgeText, rolesLine } from "./usersLogic";

export function UserBadge() {
  const who = useUi((u) => u.user);
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", away);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("mousedown", away);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);
  if (!who) return null;
  const pick = (f: () => void) => () => (setOpen(false), f());
  return (
    <div className="us-anchor" ref={box}>
      <button type="button" className={`us-me${open ? " is-open" : ""}`} aria-haspopup="menu" aria-expanded={open} title={who.name} onClick={() => setOpen(!open)}>
        {badgeText(who)}
      </button>
      {open && (
        <div className="us-menu" role="menu">
          <div className="us-menu-who">
            <span className="us-badge is-big">{badgeText(who)}</span>
            <span className="us-menu-text">
              <b>{who.name || who.account}</b>
              <span>{who.guest ? "Gast: zeichnen" : rolesLine(who)}</span>
            </span>
          </div>
          <button type="button" role="menuitem" className="us-menu-item" onClick={pick(() => openSettings({ scope: "user", area: "account" }))}>
            Konto …
          </button>
          <button type="button" role="menuitem" className="us-menu-item" disabled={who.alone} onClick={pick(() => void switchUser())}>
            Benutzer wechseln …
          </button>
        </div>
      )}
    </div>
  );
}
