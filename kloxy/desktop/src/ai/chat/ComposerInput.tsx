// The input field of the chat: Enter sends, Shift+Enter breaks the line, Shift+Tab changes the mode, "/" and "@" suggest, files can be pasted.

import type { Dispatch, RefObject, SetStateAction } from "react";
import type { AiMode } from "../../ipc";
import { suggestionsFor, type Suggestion } from "./suggestionsLogic";
import type { ChatSession } from "../ipc_chat";
import { ATTACH_REFUSED } from "./useAttachments";

export interface SuggState {
  from: number;
  to: number;
  items: Suggestion[];
  active: number;
}

export function ComposerInput({
  areaRef,
  text,
  onText,
  session,
  problem,
  onStop,
  escapeVoice,
  answerHint,
  working,
  pages,
  sugg,
  setSugg,
  pickSuggestion,
  onFocus,
  canAttach,
  attachBlobs,
  onError,
  modes,
  setMode,
  send,
}: {
  areaRef: RefObject<HTMLTextAreaElement | null>;
  text: string;
  onText: (t: string) => void;
  session: ChatSession | undefined;
  problem: string | null | undefined;
  onStop: () => void;
  escapeVoice: () => boolean;
  answerHint: string;
  working: boolean;
  pages: { num: number; title: string }[];
  sugg: SuggState | null;
  setSugg: Dispatch<SetStateAction<SuggState | null>>;
  pickSuggestion: (x: Suggestion) => void;
  onFocus: () => void;
  canAttach: boolean;
  attachBlobs: (blobs: File[]) => Promise<void>;
  onError: (m: string) => void;
  modes: AiMode[];
  setMode: (m: AiMode) => Promise<void>;
  send: () => Promise<void>;
}) {
  return (
    <textarea
      ref={areaRef}
      id="ai-input"
      rows={2}
      value={text}
      placeholder={problem ? "Auftrag entwerfen …" : answerHint || (session?.card?.kind === "question" ? "Antwort an den Agenten …" : session?.card?.kind === "plan" ? "Änderung am Plan … (Enter schickt sie)" : working ? "Wird nach der laufenden Arbeit gesendet …" : "Was soll ins Schema?")}
      aria-label="Auftrag an die KI"
      aria-autocomplete="list"
      aria-controls={sugg ? "chat-suggestions" : undefined}
      aria-activedescendant={sugg ? `chat-option-${sugg.active}` : undefined}
      onChange={(e) => {
        onText(e.target.value);
        const to = e.target.selectionStart;
        const sg = suggestionsFor(e.target.value, to, pages, modes);
        setSugg(sg ? { ...sg, to, active: 0 } : null);
      }}
      onSelect={e => {
        const { selectionStart, selectionEnd } = e.currentTarget;
        setSugg(prev => prev && selectionStart === prev.to && selectionEnd === prev.to ? prev : null);
      }}
      onBlur={() => setSugg(null)}
      onFocus={onFocus}
      onPaste={(e) => {
        const fl = Array.from(e.clipboardData.files);
        if (fl.length === 0) return;
        e.preventDefault();
        if (canAttach) void attachBlobs(fl);
        else onError(ATTACH_REFUSED);
      }}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Escape" && (e.repeat || escapeVoice())) {
          e.preventDefault();
          e.stopPropagation();
          return;
        }
        if (sugg) {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            const n = sugg.items.length;
            setSugg({ ...sugg, active: (sugg.active + (e.key === "ArrowDown" ? 1 : n - 1)) % n });
            return;
          }
          if (!e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey && (e.key === "Enter" || e.key === "Tab")) {
            e.preventDefault();
            pickSuggestion(sugg.items[sugg.active]);
            return;
          }
          if (e.key === "Escape") {
            e.preventDefault();
            setSugg(null);
            return;
          }
        }
        if (e.key === "Tab" && e.shiftKey && session && modes.length > 1) {
          // Shift+Tab: next mode (like Claude Code)
          e.preventDefault();
          void setMode(modes[(modes.indexOf(session.mode) + 1) % modes.length]);
        } else if (e.key === "Enter" && !e.shiftKey) {
          e.preventDefault();
          void send();
        } else if (e.key === "Escape") {
          // Esc stops a working agent; otherwise it leaves the field
          if (working && session) {
            e.preventDefault();
            e.stopPropagation();
            onStop();
          } else e.currentTarget.blur();
        }
      }}
      style={{ resize: "none", background: "transparent", border: 0, outline: 0, color: "var(--ink)", width: "100%" }}
    />
  );
}
