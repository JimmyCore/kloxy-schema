// Button row under the input: attach, mode, model, internet, microphone, send or stop.

import { ArrowUp, CaretDown, Globe, Microphone, Paperclip, Stop } from "@phosphor-icons/react";
import type { KeyboardEvent, PointerEvent } from "react";
import { core, type AiAgent } from "../../ipc";
import { syncAi } from "../sync";
import { stopSpeaking } from "../speech";
import { modeLabel } from "./ModeMenu";
import type { ChatChoice, ChatOptions, ChatSession } from "../ipc_chat";
import { EFFORT_NAME, shortModel } from "./status";

/** What the microphone button needs from the voice input. */
export interface MicButtonProps {
  recording: boolean;
  /** the recording runs without holding the button */
  latched: boolean;
  /** voice is switched on in the settings */
  voiceOn: boolean;
  disabled: boolean;
  onDown: (e: PointerEvent<HTMLButtonElement>) => void;
  onUp: () => void;
  onCancel: () => void;
  onKeyDown: (e: KeyboardEvent<HTMLButtonElement>) => void;
}

export function ComposerFooter({
  agent,
  session,
  opts,
  builtin,
  working,
  speaking,
  canAttach,
  canSend,
  menu,
  modeMenu,
  onPickFiles,
  onToggleMode,
  onToggleMenu,
  onChoose,
  onSend,
  mic,
}: {
  agent: AiAgent | undefined;
  session: ChatSession | undefined;
  opts: ChatOptions | null;
  builtin: boolean;
  working: boolean;
  speaking: boolean;
  canAttach: boolean;
  canSend: boolean;
  menu: boolean;
  modeMenu: boolean;
  onPickFiles: () => void;
  onToggleMode: () => void;
  onToggleMenu: () => void;
  onChoose: (p: Partial<ChatChoice>) => void;
  onSend: () => void;
  mic: MicButtonProps;
}) {
  return (
    <div className="ch-footer">
      <button type="button" className="sg-btn sg-btn--icon" aria-label="Datei anhängen" title="Datei anhängen (auch Strg+V oder hineinziehen)" disabled={!canAttach || !!agent?.problem} onClick={onPickFiles}>
        <Paperclip size={16} />
      </button>
      {!builtin && session && (
        <button type="button" className="sg-btn ch-mode" aria-haspopup="menu" aria-expanded={modeMenu} title="Modus und Kostengrenze (Umschalt+Tab)" onClick={onToggleMode}>
          {modeLabel(session.mode)}
          <CaretDown size={8} weight="bold" aria-hidden="true" />
        </button>
      )}
      {builtin ? (
        <span className="sg-muted" style={{ flex: 1, padding: "0 6px" }}>ohne KI</span>
      ) : (
        <button type="button" className="sg-btn ch-model" aria-haspopup="menu" aria-expanded={menu} title={`${opts?.effective ?? "Modell"}${opts?.choice.effort ? `, Denkstufe ${EFFORT_NAME[opts.choice.effort] ?? opts.choice.effort}` : ""}`} disabled={!opts} onClick={onToggleMenu}>
          <span className="t">{shortModel(opts?.effective ?? session?.effective ?? agent?.model ?? "Modell")}</span>
          <CaretDown size={8} weight="bold" aria-hidden="true" />
        </button>
      )}
      {!builtin && (
        <button
          type="button"
          className={`sg-btn sg-btn--icon${opts?.web.on ? " is-on" : ""}`}
          aria-label="Internet"
          aria-pressed={!!opts?.web.on}
          title={opts ? `Internet ${opts.web.on ? "an" : "aus"}${opts.web.note ? `: ${opts.web.note}` : ""}` : "Internet"}
          disabled={!opts?.web.available || opts.working}
          onClick={() => opts && onChoose({ web: opts.web.on ? false : null })}
        >
          <Globe size={16} />
        </button>
      )}
      {!builtin && (speaking ? (
        <button type="button" className="sg-btn sg-btn--icon" aria-label="Ausgabe unterbrechen" title="Ausgabe unterbrechen (Esc)" onClick={stopSpeaking}>
          <Stop size={14} weight="fill" />
        </button>
      ) : (
        <button
          type="button"
          className={`sg-btn sg-btn--icon${mic.recording ? " is-hot" : ""}`}
          aria-label="Sprechen"
          aria-pressed={mic.recording}
          title={mic.voiceOn ? (mic.latched ? "Aufnahme läuft (Klick erkennt, Esc bricht ab)" : "Sprechen (gedrückt halten oder F8)") : "Sprache einrichten"}
          disabled={mic.disabled}
          onPointerDown={mic.onDown}
          onPointerUp={mic.onUp}
          onPointerCancel={mic.onCancel}
          onKeyDown={mic.onKeyDown}
        >
          {mic.latched ? <Stop size={14} weight="fill" /> : <Microphone size={16} weight={mic.voiceOn ? "regular" : "light"} />}
        </button>
      ))}
      {working ? (
        <button type="button" className="sg-btn sg-btn--icon" aria-label="Stoppen" title="Stoppen" onClick={() => session && void core.aiStop(session.id).then(syncAi)}>
          <Stop size={14} weight="fill" />
        </button>
      ) : (
        <button type="button" className="sg-btn sg-btn--icon sg-btn--primary" aria-label="Senden" title="Senden (Enter)" disabled={!canSend} onClick={onSend}>
          <ArrowUp size={14} weight="bold" />
        </button>
      )}
    </div>
  );
}
