// The sign-in dialog: choose a person of the company or go on as a guest, or, for a company without users, name the
// first one. Opens at start when the core cannot sign in alone, and from the user menu to switch.

import { useEffect, useState } from "react";
import { store, useUi } from "../state";
import { usersIpc, type User } from "./ipc";
import { signedIn } from "./session";
import { initials, rolesLine } from "./usersLogic";

const message = (e: unknown): string => (e instanceof Error ? e.message : String(e));

function Frame({ title, children, foot, onEscape }: { title: string; children: React.ReactNode; foot: React.ReactNode; onEscape?: () => void }) {
  return (
    <div className="us-scrim">
      <div className="sg-pop us-dlg" role="dialog" aria-label={title} onKeyDown={(e) => e.key === "Escape" && onEscape && (e.stopPropagation(), onEscape())}>
        <div className="us-head">{title}</div>
        <div className="us-body">{children}</div>
        <div className="us-foot">{foot}</div>
      </div>
    </div>
  );
}

function Choose({ account, users }: { account: string; users: User[] }) {
  const switching = useUi((u) => u.user !== null);
  const [pick, setPick] = useState<string | null>(users[0]?.account ?? null);
  const [err, setErr] = useState("");
  const go = (listed: string | null) => {
    setErr("");
    usersIpc.choose(listed).then(signedIn, (e) => setErr(message(e)));
  };
  const cancel = () => store.set({ signIn: null });
  return (
    <Frame
      title="Anmelden"
      onEscape={switching ? cancel : undefined}
      foot={
        <>
          <button type="button" className="sg-btn sg-btn--secondary us-left" onClick={() => go(null)}>
            Als Gast fortfahren
          </button>
          {switching && (
            <button type="button" className="sg-btn sg-btn--secondary" onClick={cancel}>
              Abbrechen
            </button>
          )}
          <button type="button" className="sg-btn sg-btn--primary" disabled={!pick} onClick={() => go(pick)}>
            Anmelden
          </button>
        </>
      }
    >
      {users.length > 0 ? (
        <div className="us-list" role="listbox" aria-label="Benutzer der Firma">
          {users.map((u) => (
            <div key={u.account} role="option" tabIndex={0} aria-selected={pick === u.account} className="us-person" onClick={() => setPick(u.account)} onDoubleClick={() => go(u.account)} onKeyDown={(e) => e.key === "Enter" && go(u.account)}>
              <span className="us-badge">{u.short || initials(u.name)}</span>
              <span className="us-name">{u.name}</span>
              <span className="us-roles">{rolesLine(u)}</span>
            </div>
          ))}
        </div>
      ) : (
        <div className="us-muted">Die Firma führt keine Benutzerliste.</div>
      )}
      <div className="us-muted">Windows-Konto: {account || "unbekannt"}</div>
      {err && <div className="us-err">{err}</div>}
    </Frame>
  );
}

function FirstRun() {
  const [name, setName] = useState("");
  const [short, setShort] = useState("");
  const [typed, setTyped] = useState(false);
  const [err, setErr] = useState("");
  useEffect(() => {
    if (!typed) setShort(initials(name));
  }, [name, typed]);
  const ready = name.trim() !== "" && short.trim() !== "";
  const go = () => {
    if (!ready) return;
    setErr("");
    usersIpc.firstRun(name.trim(), short.trim()).then(signedIn, (e) => setErr(message(e)));
  };
  return (
    <Frame
      title="Willkommen bei Kloxy"
      foot={
        <button type="button" className="sg-btn sg-btn--primary" disabled={!ready} onClick={go}>
          Weiter
        </button>
      }
    >
      <div className="us-preview">
        <span className="us-badge" aria-hidden>{short.trim() || "–"}</span>
        <div>
          <strong>{name.trim() || "Dein Profil"}</strong>
          <div className="us-muted">So erscheinst du in Revisionen und Schriftfeldern.</div>
        </div>
      </div>
      <div className="us-fields">
        <label className="us-field">
          <span>Name</span>
          <input className="sg-input" value={name} autoFocus placeholder="Vor- und Nachname" autoComplete="name"
            onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && go()} />
        </label>
        <label className="us-field">
          <span>Kürzel</span>
          <input className="sg-input us-short" value={short} maxLength={4} placeholder="Auto"
            onChange={(e) => {
              setShort(e.target.value);
              setTyped(e.target.value !== "");
            }}
            onKeyDown={(e) => e.key === "Enter" && go()} />
        </label>
      </div>
      {err && <div className="us-err">{err}</div>}
    </Frame>
  );
}

/** The dialog while the start or the user menu asks. */
export function SignInDialog() {
  const s = useUi((u) => u.signIn);
  if (!s || s.kind === "ready") return null;
  return s.kind === "choose" ? <Choose account={s.account} users={s.users} /> : <FirstRun />;
}
