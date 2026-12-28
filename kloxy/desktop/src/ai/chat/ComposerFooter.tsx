// Button row under the input: attach, mode, model, internet, microphone, send or stop.

import { ArrowUp, Globe, Microphone, Plus, Stop } from "@phosphor-icons/react";
import type { KeyboardEvent, PointerEvent, ReactNode } from "react";
import type { AiAgent } from "../../ipc";
import { stopSpeaking } from "../speech";
import type { ChatChoice, ChatOptions } from "../ipc_chat";
import { OptionsMenu } from "./OptionsMenu";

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
  children,
  agent,
  opts,
  builtin,
  working,
  speaking,
  canAttach,
  canSend,
  modeControl,
  onPickFiles,
  onVoice,
  onChoose,
  onSend,
  onStop,
  optionsError,
  retryOptions,
  mic,
}: {
  children: ReactNode;
  agent: AiAgent | undefined;
  opts: ChatOptions | null;
  builtin: boolean;
  working: boolean;
  speaking: boolean;
  canAttach: boolean;
  canSend: boolean;
  modeControl: ReactNode;
  onPickFiles: () => void;
  onVoice: () => void;
  onChoose: (p: Partial<ChatChoice>) => void;
  onSend: () => void;
  onStop: () => void;
  optionsError: string;
  retryOptions: () => void;
  mic: MicButtonProps;
}) {
  return (
    <>
      <div className="sg-input-ki">
        {children}
        <div className="ch-actions">
          <button type="button" className="sg-btn sg-btn--icon" aria-label="Datei anhängen" title="Datei anhängen (auch Strg+V oder hineinziehen)" disabled={!canAttach || !!agent?.problem} onClick={onPickFiles}>
            <Plus size={18} />
          </button>
          <span style={{ flex: 1 }} />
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
            <button type="button" className="sg-btn sg-btn--icon" aria-label="Stoppen" title="Stoppen" onClick={onStop}>
              <Stop size={14} weight="fill" />
            </button>
          ) : null}
          {(!working || canSend) && (
            <button type="button" className="sg-btn sg-btn--icon ch-send" aria-label={working ? "In Warteschlange" : "Senden"} title={working ? "Nach dem laufenden Auftrag senden (Enter)" : "Senden (Enter)"} disabled={!canSend} onClick={onSend}>
              <ArrowUp size={14} weight="bold" />
            </button>
          )}
        </div>
      </div>
      <div className="ch-footer">
        {!builtin && modeControl}
        {builtin ? (
          <span className="sg-muted" style={{ flex: 1, padding: "0 6px" }}>ohne KI</span>
        ) : opts ? (
          <OptionsMenu opts={opts} onChoice={onChoose} onVoice={onVoice} />
        ) : optionsError ? (
          <button type="button" className="sg-btn" title={optionsError} onClick={retryOptions}>Modell neu laden</button>
        ) : <span className="sg-muted">Modell …</span>}
      </div>
    </>
  );
}
