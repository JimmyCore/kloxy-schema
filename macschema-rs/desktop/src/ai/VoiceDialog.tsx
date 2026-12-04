// Spracheinstellung des Chats: Erkennung (Anbieter, Modell, Sprache), Sprachausgabe (KI-Stimme oder Systemstimme),
// Probehören. Gespeichert wird im Kern (`sprache.json`); Schlüssel gibt es hier nicht (KI-Zugang).

import { useEffect, useState } from "react";
import { voice, type VoiceConfig, type VoiceInfo } from "../ipc_chat";
import { preview, stopSpeaking, useSpeaking } from "./speech";
import { store } from "../state";

const SAMPLE = "Hallo, ich bin kloxy. Das Schütz -K1 steht auf Blatt 3, die Spule liegt an N.";

/** Wie die Stimmen klingen (OpenAI); unbekannte Stimmen eines anderen Servers stehen ohne Beschreibung da. */
const VOICE_NOTE: Record<string, string> = {
  marin: "weiblich, klar",
  nova: "weiblich, hell",
  shimmer: "weiblich, weich",
  coral: "weiblich, warm",
  sage: "weiblich, ruhig",
  alloy: "neutral",
  cedar: "männlich, klar",
  ash: "männlich",
  ballad: "männlich, weich",
  echo: "männlich",
  fable: "männlich, britisch",
  onyx: "männlich, tief",
  verse: "männlich",
};

/** Profil „kloxy“: Frauenstimme aus der nahen Zukunft, lebendig und mit Gefühl, leicht futuristischer Klang. */
function kloxyProfile(info: VoiceInfo): Partial<VoiceConfig> {
  return { ai_voice: true, tts_model: "gpt-4o-mini-tts", tts_voice: "marin", tts_instructions: info.default_instructions, tts_fx: "futur" };
}

function Row({ label, children, tall }: { label: string; children: React.ReactNode; tall?: boolean }) {
  return (
    <div className="sg-field" style={{ gridTemplateColumns: "150px 1fr", ...(tall ? { height: "auto", alignItems: "start", padding: "4px var(--space-4)" } : {}) }}>
      <label>{label}</label>
      {children}
    </div>
  );
}

export function VoiceDialog({ onClose }: { onClose: () => void }) {
  const [info, setInfo] = useState<VoiceInfo | null>(null);
  const [cfg, setCfg] = useState<VoiceConfig | null>(null);
  const [msg, setMsg] = useState("");
  const speaking = useSpeaking();
  useEffect(() => {
    void voice.info().then((i) => {
      setInfo(i);
      // ohne Anbieter gleich den ersten wählen, damit „einschalten“ genügt
      setCfg({ ...i.config, stt_provider: i.config.stt_provider || i.providers[0]?.id || "" });
    }).catch((e) => setMsg(String(e)));
    return () => stopSpeaking();
  }, []);
  if (!info || !cfg) {
    return null;
  }
  const set = (p: Partial<VoiceConfig>) => setCfg({ ...cfg, ...p });
  const save = async () => {
    try {
      await voice.set(cfg);
      onClose();
    } catch (e) {
      setMsg(String(e));
    }
  };
  const test = async () => {
    setMsg("");
    const e = await preview(cfg, SAMPLE);
    if (e) setMsg(e);
  };
  return (
    <div style={{ position: "fixed", inset: 0, background: "var(--scrim, rgba(0,0,0,.45))", display: "grid", placeItems: "center", zIndex: 60 }} onMouseDown={onClose} onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div className="sg-pop" role="dialog" aria-label="Sprache" style={{ width: 520, maxHeight: "86vh", overflow: "auto", padding: 0 }} onMouseDown={(e) => e.stopPropagation()}>
        <div className="sg-ins-head"><b>Sprache</b><span className="what">F8 oder Mikrofon: Sprachmodus.</span></div>
        <div style={{ display: "grid", gap: 2, padding: "8px 0" }}>
          <Row label="Spracheingabe">
            <label className="sg-cb"><input type="checkbox" checked={cfg.enabled} onChange={(e) => set({ enabled: e.target.checked })} />eingeschaltet</label>
          </Row>
          <Row label="Erkennung über">
            {info.providers.length === 0 ? (
              <button type="button" className="sg-btn sg-btn--primary" style={{ justifySelf: "start" }} onClick={() => { onClose(); store.set({ dialog: "access" }); }}>OpenAI-Zugang einrichten …</button>
            ) : (
            <select className="sg-input" value={cfg.stt_provider} onChange={(e) => set({ stt_provider: e.target.value })} aria-label="Anbieter der Erkennung">
              {info.providers.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
            </select>
            )}
          </Row>
          <Row label="Erkennungsmodell">
            <input className="sg-input sg-mono" value={cfg.stt_model} spellCheck={false} onChange={(e) => set({ stt_model: e.target.value })} aria-label="Erkennungsmodell" />
          </Row>
          <Row label="Sprache">
            <input className="sg-input sg-mono" style={{ width: 80 }} value={cfg.language} spellCheck={false} onChange={(e) => set({ language: e.target.value })} aria-label="Sprache als Kürzel" />
          </Row>
          <Row label="Fachwörter">
            <input className="sg-input" value={cfg.vocabulary.join(", ")} placeholder="eigene Begriffe, durch Komma getrennt" onChange={(e) => set({ vocabulary: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })} aria-label="Eigene Fachwörter" />
          </Row>
          <Row label="Sprachmodus">
            <select className="sg-input" value={cfg.conversation ? "g" : "d"} onChange={(e) => set({ conversation: e.target.value === "g" })} aria-label="Sprachmodus">
              <option value="g">Gespräch mit kloxy: sie verteilt die Aufträge</option>
              <option value="d">Diktat: Text ins Eingabefeld</option>
            </select>
          </Row>
          {cfg.conversation && (
            <Row label="Gespräch">
              <select className="sg-input" value={cfg.realtime ? "rt" : "k"} onChange={(e) => set({ realtime: e.target.value === "rt" })} aria-label="Art des Gesprächs">
                <option value="rt">Echtzeit wie ChatGPT (OpenAI, ins Wort fallen möglich)</option>
                <option value="k">Erkennung, Text, Stimme (jeder Anbieter)</option>
              </select>
            </Row>
          )}
          {cfg.conversation && cfg.realtime && (
            <Row label="Echtzeit-Modell">
              <select className="sg-input" value={cfg.realtime_model} onChange={(e) => set({ realtime_model: e.target.value })} aria-label="Echtzeit-Modell">
                {[...new Set([...info.realtime_models, cfg.realtime_model])].map((m) => <option key={m} value={m}>{m === "gpt-realtime-mini" ? `${m} (günstiger)` : m}</option>)}
              </select>
            </Row>
          )}
          {!cfg.conversation && (
            <Row label="Erkannten Text">
              <label className="sg-cb"><input type="checkbox" checked={cfg.auto_send} onChange={(e) => set({ auto_send: e.target.checked })} />sofort senden (sonst ins Eingabefeld)</label>
            </Row>
          )}
          <div style={{ borderTop: "1px solid var(--line)", margin: "6px 0" }} />
          <Row label="Antworten">
            <label className="sg-cb"><input type="checkbox" checked={cfg.speak_replies} onChange={(e) => set({ speak_replies: e.target.checked })} />vorlesen</label>
          </Row>
          <Row label="Stimme">
            <label className="sg-cb"><input type="checkbox" checked={cfg.ai_voice} onChange={(e) => set({ ai_voice: e.target.checked })} />KI-Stimme (sonst Systemstimme)</label>
          </Row>
          {cfg.ai_voice && (
            <>
              <Row label="Profil">
                <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                  <button type="button" className={`sg-btn sg-btn--secondary${cfg.tts_instructions === info.default_instructions ? " is-on" : ""}`} onClick={() => set(kloxyProfile(info))}>kloxy</button>
                </div>
              </Row>
              <Row label="Sprachmodell">
                <select className="sg-input" value={cfg.tts_model} onChange={(e) => set({ tts_model: e.target.value })} aria-label="Sprachausgabe-Modell">
                  {[...new Set([...info.tts_models, cfg.tts_model])].map((m) => <option key={m} value={m}>{m}</option>)}
                </select>
              </Row>
              <Row label="KI-Stimme">
                <select className="sg-input" value={cfg.tts_voice} onChange={(e) => set({ tts_voice: e.target.value })} aria-label="Stimme">
                  {[...new Set([...info.voices, cfg.tts_voice])].map((m) => <option key={m} value={m}>{VOICE_NOTE[m] ? `${m} (${VOICE_NOTE[m]})` : m}</option>)}
                </select>
              </Row>
              <Row label="Sprechweise" tall>
                <textarea className="sg-input" rows={3} style={{ height: "auto", resize: "vertical", lineHeight: "16px", padding: "4px 6px" }} value={cfg.tts_instructions} placeholder={info.default_instructions} onChange={(e) => set({ tts_instructions: e.target.value })} aria-label="Sprechweise" />
              </Row>
              <Row label="Klang">
                <select className="sg-input" value={cfg.tts_fx} onChange={(e) => set({ tts_fx: e.target.value })} aria-label="Klang der Stimme">
                  <option value="">natürlich</option>
                  <option value="futur">futuristisch (Schimmer, heller Raum)</option>
                  <option value="holo">Hologramm (Flanger, Synthese, weiter Raum)</option>
                </select>
              </Row>
            </>
          )}
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "10px var(--form-pad)", borderTop: "1px solid var(--line)" }}>
          <span className="sg-muted" style={{ flex: 1, minHeight: 16, overflow: "hidden", textOverflow: "ellipsis" }} title={msg}>{msg || (!info.ready ? info.problem : cfg.conversation && cfg.realtime && !info.realtime_ready ? `Echtzeit: ${info.realtime_problem}` : "Bereit.")}</span>
          {speaking ? <button type="button" className="sg-btn sg-btn--secondary" onClick={stopSpeaking}>Stopp</button> : <button type="button" className="sg-btn sg-btn--secondary" onClick={() => void test()}>Probehören</button>}
          <button type="button" className="sg-btn sg-btn--secondary" onClick={onClose}>Abbrechen</button>
          <button type="button" className="sg-btn sg-btn--primary" onClick={() => void save()}>Speichern</button>
        </div>
      </div>
    </div>
  );
}
