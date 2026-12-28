import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import { createPortal } from "react-dom";
import { suggestionPlacement, type Suggestion } from "./suggestionsLogic";

export function SuggestList({ input, items, active, onPick }: {
  input: RefObject<HTMLTextAreaElement | null>;
  items: Suggestion[];
  active: number;
  onPick: (s: Suggestion) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState<ReturnType<typeof suggestionPlacement>>();
  useLayoutEffect(() => {
    const anchor = input.current?.closest(".sg-input-ki");
    if (!anchor) return;
    const place = () => setPosition(suggestionPlacement(anchor.getBoundingClientRect(), innerWidth, innerHeight));
    const observer = new ResizeObserver(place);
    observer.observe(anchor);
    const thread = anchor.closest(".ch-thread");
    if (thread) observer.observe(thread);
    thread?.addEventListener("scroll", place);
    window.addEventListener("resize", place);
    place();
    return () => {
      observer.disconnect();
      thread?.removeEventListener("scroll", place);
      window.removeEventListener("resize", place);
    };
  }, [input]);
  useLayoutEffect(() => {
    ref.current?.querySelector(".is-checked")?.scrollIntoView({ block: "nearest" });
  }, [active, position]);
  if (!position) return null;
  return createPortal(
    <div ref={ref} id="chat-suggestions" className="sg-menu ch-suggest" role="listbox" aria-label="Vorschläge" style={position}
      onMouseDown={e => e.preventDefault()}>
      {items.map((s, i) => (
        <div key={s.key} id={`chat-option-${i}`} role="option" aria-selected={i === active}
          className={`sg-mi${i === active ? " is-checked" : ""}`} onClick={() => onPick(s)} title={s.hint}>
          <span>{s.label}</span>
          <small>{s.hint}</small>
        </div>
      ))}
    </div>, document.body);
}
