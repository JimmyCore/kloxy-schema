// KI-Zugang als ein Baustein, gleich im Dialog „KI-Zugang“ und in Einstellungen › KI: Anbieter hinzufügen, Schlüssel
// einfügen (wird sofort geprüft), Zustand klar lesbar (Verbunden / Schlüssel fehlt / Fehler mit Grund), Standard wählen,
// entfernen. Schlüssel liegen nur im Schlüsselbund von Windows; hier wird nie einer angezeigt.

import { useEffect, useState } from "react";
import { CheckCircle, Warning, XCircle, Trash, Plus } from "@phosphor-icons/react";
import { syncAi } from "./sync";
import { core, type AiProvider, type AiProviderKind } from "../ipc";
import "./chat.css";

type Test = { ok: boolean; message: string; busy?: boolean };
// Ergebnis der letzten Prüfung je Anbieter, auch nach dem Schliessen des Dialogs
const tests = new Map<string, Test>();

const ADD: { kind: AiProviderKind; label: string; title: string }[] = [
  { kind: "OpenAi", label: "OpenAI", title: "GPT-Modelle, Spracherkennung und KI-Stimme" },
  { kind: "Anthropic", label: "Anthropic", title: "Claude-Modelle für Aufträge" },
  { kind: "OpenAiCompatible", label: "Kompatibel / lokal", title: "Mistral, OpenRouter, Groq, Ollama, LM Studio …" },
];

function state(p: AiProvider, t: Test | undefined): { icon: React.ReactNode; text: string; cls: string } {
  if (!p.enabled) return { icon: <XCircle size={14} />, text: "Ausgeschaltet", cls: "is-off" };
  if (t?.busy) return { icon: null, text: "Prüft …", cls: "" };
  if (t && !t.ok) return { icon: <XCircle size={14} weight="fill" />, text: "Keine Verbindung", cls: "is-bad" };
  if (t?.ok) return { icon: <CheckCircle size={14} weight="fill" />, text: "Verbunden", cls: "is-ok" };
  if (p.key === "fehlt") return { icon: <Warning size={14} weight="fill" />, text: "Schlüssel fehlt", cls: "is-warn" };
  return { icon: null, text: p.key === "umgebung" ? `Schlüssel aus ${p.env}` : p.key === "nicht noetig" ? "Ohne Schlüssel" : "Schlüssel gespeichert", cls: "" };
}

export function ProviderList({ onChanged }: { onChanged?: () => void }) {
  const [list, setList] = useState<AiProvider[] | null>(null);
  const [key, setKey] = useState<Record<string, string>>({});
  const [, redraw] = useState(0);
  const [msg, setMsg] = useState("");
  const load = () => core.aiProviders().then(setList).catch((e) => setMsg(String(e)));
  useEffect(() => {
    void load();
  }, []);
  const changed = async () => {
    await load();
    void syncAi();
    onChanged?.();
  };
  const run = async (f: () => Promise<unknown>) => {
    setMsg("");
    try {
      await f();
    } catch (e) {
      setMsg(String(e));
    }
    await changed();
  };
  const test = async (id: string) => {
    tests.set(id, { ok: false, message: "", busy: true });
    redraw((n) => n + 1);
    try {
      tests.set(id, await core.aiProviderTest(id));
    } catch (e) {
      tests.set(id, { ok: false, message: String(e) });
    }
    await changed();
  };
  const saveKey = async (id: string) => {
    const k = (key[id] ?? "").trim();
    if (!k) return;
    setMsg("");
    try {
      await core.aiSetKey(id, k);
      setKey((m) => ({ ...m, [id]: "" }));
    } catch (e) {
      setMsg(String(e));
      return;
    }
    // gleich prüfen: dann steht da „Verbunden“ oder der Grund
    await test(id);
  };
  const add = (kind: AiProviderKind) =>
    run(async () => {
      const id = await core.aiProviderAdd(kind);
      tests.delete(id);
      // das Schlüsselfeld des neuen Anbieters gleich bereit
      window.setTimeout(() => document.getElementById(`pk-${id}`)?.focus(), 60);
    });

  if (!list) return <div className="pv-empty sg-muted">{msg || "Lädt …"}</div>;
  return (
    <div className="pv">
      {list.length === 0 && <div className="pv-empty">Noch kein KI-Anbieter. Einen hinzufügen:</div>}
      {list.map((p) => {
        const t = tests.get(p.id);
        const st = state(p, t);
        const compat = p.kind_id === "OpenAiCompatible";
        return (
          <div key={p.id} className="pv-row">
            <div className="pv-head">
              <b className="pv-name">{p.name}</b>
              <span className="sg-muted pv-kind">{p.kind}</span>
              <span className={`pv-state ${st.cls}`}>{st.icon}{st.text}</span>
            </div>
            {p.needs_key && (
              <div className="pv-line">
                <input
                  id={`pk-${p.id}`}
                  className="sg-input sg-mono"
                  type="password"
                  autoComplete="off"
                  spellCheck={false}
                  placeholder={p.key === "fehlt" ? (p.kind_id === "OpenAi" ? "API-Schlüssel einfügen (sk-…)" : p.kind_id === "Anthropic" ? "API-Schlüssel einfügen (sk-ant-…)" : "API-Schlüssel einfügen") : "Neuen Schlüssel einfügen, um ihn zu ersetzen"}
                  aria-label={`API-Schlüssel ${p.name}`}
                  value={key[p.id] ?? ""}
                  onChange={(e) => setKey({ ...key, [p.id]: e.target.value })}
                  onKeyDown={(e) => e.key === "Enter" && void saveKey(p.id)}
                />
                <button type="button" className="sg-btn sg-btn--primary" disabled={!(key[p.id] ?? "").trim()} onClick={() => void saveKey(p.id)}>Speichern</button>
              </div>
            )}
            {compat && (
              <div className="pv-line">
                <input className="sg-input sg-mono" defaultValue={p.base_url} placeholder={p.url} aria-label={`Adresse ${p.name}`} spellCheck={false} onBlur={(e) => e.target.value.trim() !== p.base_url && void run(() => core.aiProviderUpdate(p.id, { base_url: e.target.value }))} />
              </div>
            )}
            {p.kind_id !== "Anthropic" && (
              <div className="pv-line">
                <input className="sg-input sg-mono" defaultValue={p.strong_model} placeholder={p.voice ? "Modell für Aufträge, z. B. gpt-5 (leer: nur Sprache)" : "Modell für Aufträge"} aria-label={`Modell für Aufträge ${p.name}`} spellCheck={false} onBlur={(e) => e.target.value.trim() !== p.strong_model && void run(() => core.aiProviderUpdate(p.id, { strong_model: e.target.value }))} />
              </div>
            )}
            {t && !t.ok && !t.busy && t.message && <div className="pv-why">{t.message}</div>}
            {t?.ok && <div className="pv-ok sg-muted">{t.message}{p.voice ? " Sprache möglich." : ""}</div>}
            <div className="pv-acts">
              <button type="button" className="sg-btn sg-btn--secondary" disabled={t?.busy || (p.needs_key && p.key === "fehlt")} onClick={() => void test(p.id)}>Verbindung prüfen</button>
              <label className="sg-cb" title="Agenten ohne eigenen Anbieter nehmen diesen">
                <input type="radio" name="pv-default" checked={p.is_default} onChange={() => void run(() => core.aiProviderDefault(p.id))} />
                Standard
              </label>
              <label className="sg-cb">
                <input type="checkbox" checked={p.enabled} onChange={(e) => void run(() => core.aiProviderUpdate(p.id, { enabled: e.target.checked }))} />
                Ein
              </label>
              <span style={{ flex: 1 }} />
              <button type="button" className="sg-btn sg-btn--icon" aria-label={`${p.name} entfernen`} title="Anbieter und Schlüssel entfernen" onClick={() => void run(() => core.aiProviderRemove(p.id))}>
                <Trash size={14} />
              </button>
            </div>
          </div>
        );
      })}
      <div className="pv-add">
        {ADD.map((a) => (
          <button key={a.kind} type="button" className="sg-btn sg-btn--secondary" title={a.title} onClick={() => void add(a.kind)}>
            <Plus size={12} weight="bold" />
            {a.label}
          </button>
        ))}
      </div>
      {msg && <div className="pv-why">{msg}</div>}
    </div>
  );
}
