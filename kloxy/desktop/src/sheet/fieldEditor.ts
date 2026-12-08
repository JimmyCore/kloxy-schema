// Ein Feld des Schriftfelds direkt am Blatt ändern (Datum, Gepr., Bearb., Titel, Index, Projekt …): ein Eingabefeld genau über
// dem Feld, Enter speichert (Kern-Befehl `form.field`), Esc bricht ab. Daneben „Dialog …“ für die ganze Angabe. Kantig, ohne
// Schatten; das Feld folgt nicht dem Scrollen (Scrollen oder Zoomen schliesst es).

import type { InputOut } from "../ipc";
import type { SheetController } from "./controller";

type Field = NonNullable<InputOut["field"]>;

let open: HTMLDivElement | null = null;

/** Ein offenes Eingabefeld schliessen (ohne zu speichern). */
export function closeFieldEditor() {
  open?.remove();
  open = null;
}

/**
 * Eingabefeld über `f` auf Blatt `page`. `commit` schickt das Argument an den Kern und liefert Erfolg und Meldung; `dialog` öffnet den
 * grossen Dialog der Angabe.
 */
export function openFieldEditor(c: SheetController, f: Field & { key: string; obj_rect: [number, number, number, number] }, page: number, commit: (arg: string) => Promise<{ ok: boolean; message: string }>, dialog: (cmd: string) => void) {
  closeFieldEditor();
  const slot = c.layout().find((s) => s.num === page);
  const p = c.pages.find((q) => q.info.num === page);
  if (!slot || !p) return;
  const ph = p.info.paper[3];
  const host = c.over.getBoundingClientRect();
  const x0 = host.left + slot.left + f.rect[0] * c.zoom;
  const y0 = host.top + slot.top - c.scrollY + (ph - f.rect[3]) * c.zoom;
  const w = Math.max(170, (f.rect[2] - f.rect[0]) * c.zoom + 8);
  const box = document.createElement("div");
  box.className = "sg-fieldedit";
  box.style.left = `${Math.round(Math.min(x0 - 4, window.innerWidth - w - 120))}px`;
  box.style.top = `${Math.round(Math.max(4, y0 - 4))}px`;
  const label = document.createElement("div");
  label.className = "sg-fieldedit-label";
  label.textContent = f.key.startsWith("Pge_cre") ? `${f.label} (z. B. 22.09.14)` : f.label;
  const input = document.createElement("input");
  input.className = "sg-input";
  input.value = f.value;
  input.style.width = `${Math.round(w)}px`;
  input.setAttribute("aria-label", f.label);
  const more = document.createElement("button");
  more.type = "button";
  more.className = "sg-btn";
  more.textContent = "Dialog …";
  more.title = "Die ganze Angabe im Dialog öffnen";
  const err = document.createElement("div");
  err.className = "sg-fieldedit-err";
  const row = document.createElement("div");
  row.className = "sg-fieldedit-row";
  row.append(input, more);
  box.append(label, row, err);
  document.body.append(box);
  open = box;
  input.focus();
  input.select();
  let busy = false;
  const save = async () => {
    if (busy) return;
    busy = true;
    const rect = f.obj_rect.map((v) => String(Math.round(v * 1000) / 1000)).join(",");
    const r = await commit(`blatt=${page};feld=${f.key};rect=${rect};wert=${input.value.replace(/;/g, ",")}`);
    busy = false;
    if (r.ok) closeFieldEditor();
    else {
      err.textContent = r.message;
      input.focus();
    }
  };
  input.addEventListener("keydown", (e) => {
    e.stopPropagation();
    if (e.key === "Enter") {
      e.preventDefault();
      void save();
    } else if (e.key === "Escape") {
      e.preventDefault();
      closeFieldEditor();
    }
  });
  // „Dialog …“ nimmt den Fokus nicht weg, bevor der Klick ankommt
  more.addEventListener("mousedown", (e) => e.preventDefault());
  more.addEventListener("click", () => {
    closeFieldEditor();
    dialog(f.cmd);
  });
  // Klick daneben: abbrechen (Speichern nur mit Enter)
  const outside = (e: MouseEvent) => {
    if (open === box && !box.contains(e.target as Node)) {
      closeFieldEditor();
      window.removeEventListener("mousedown", outside, true);
    }
  };
  window.setTimeout(() => window.addEventListener("mousedown", outside, true), 0);
}
