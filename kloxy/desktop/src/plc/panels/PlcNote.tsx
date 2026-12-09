import { usePlc } from "../store";

export function Note() {
  const note = usePlc((s) => s.note);
  const error = usePlc((s) => s.error);
  if (error) return <div className="plc-note is-error">{error}</div>;
  if (!note) return null;
  return (
    <div className={`plc-note${note.ok ? "" : " is-error"}`} role="status">
      {note.text}
    </div>
  );
}
