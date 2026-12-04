// Sprachmodus des Chats: an Stelle des Verlaufs die Sprachwolke, darunter ein Wort für den Zustand, was du gesagt hast
// und was kloxy sagt. Unten, was auf dich wartet (Vorschlag, Rückfragen) mit Knöpfen, damit nichts im Verlauf gesucht
// werden muss. Klick auf die Wolke: sprechen / fertig gesprochen / ins Wort fallen. Die Fläche ist die des Verlaufs.

import { useEffect, useRef, useState, type ReactNode } from "react";
import { X } from "@phosphor-icons/react";
import { VoiceOrb } from "./VoiceOrb";
import type { OrbMode } from "./voiceLevel";

const WORD: Record<OrbMode, string> = { idle: "Bereit", listen: "Hört zu", think: "Denkt nach", speak: "Spricht" };
const ACTION: Record<OrbMode, string> = { idle: "Sprechen", listen: "Fertig gesprochen", think: "Unterbrechen", speak: "Unterbrechen" };

export function VoiceStage({ mode, word, heard, said, actions, onOrb, onClose }: { mode: OrbMode; word?: string; heard: string; said?: string; actions?: ReactNode; onOrb: () => void; onClose: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const acts = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState(160);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      const { width, height } = el.getBoundingClientRect();
      // Platz für Zustand, Gesagtes und die Zeilen „wartet auf dich“
      const below = 112 + (acts.current?.offsetHeight ?? 0);
      setSize(Math.round(Math.max(96, Math.min(300, width - 32, height - below))));
    });
    ro.observe(el);
    if (acts.current) ro.observe(acts.current);
    return () => ro.disconnect();
  }, []);
  return (
    <div ref={box} className="vv">
      <button type="button" className="sg-btn sg-btn--icon vv-close" aria-label="Sprachmodus schliessen" title="Zum Verlauf (Esc)" onClick={onClose}>
        <X size={14} />
      </button>
      <div className="vv-main">
        <button type="button" className="vv-orb" aria-label={ACTION[mode]} title={ACTION[mode]} onClick={onOrb}>
          <VoiceOrb mode={mode} size={size} />
        </button>
        <div className="vv-word" aria-live="polite">{word ?? WORD[mode]}</div>
        <div className="vv-heard" title={heard}>{heard}</div>
        <div className="vv-said" title={said}>{said}</div>
      </div>
      <div ref={acts} className="vv-acts">{actions}</div>
    </div>
  );
}
