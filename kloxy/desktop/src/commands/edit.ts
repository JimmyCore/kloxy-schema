// Bearbeiten und Navigation in der Oberfläche: Einfügen an der Zeigerstelle, Pfeiltasten, F2, Sprünge des Kerns.
// Die Logik liegt im Kern (`kxcore::{clipboard, search, xlink}`); hier steht nur, was Zeiger, Ansicht und Dialoge brauchen.

import { edit, type Goto, type LinkChoice } from "../ipc_edit";
import { openPanel } from "../shell/panels/index";
import { store, view } from "../state";
import { selectionPatch } from "../selection";
import { execKernel } from "./registry";

/** Einfügen (Strg+V) an der letzten Zeigerstelle auf dem Blatt; ohne Zeiger um zwei Rasterschritte versetzt. */
export async function pasteAtPointer(original: boolean) {
  const p = store.get().pointer;
  const arg = original ? (p ? `seite=${p.page}` : undefined) : p ? `seite=${p.page};x=${p.x.toFixed(2)};y=${p.y.toFixed(2)}` : undefined;
  await execKernel(original ? "edit.paste.orig" : "edit.paste", arg);
}

/** Pfeiltasten: Schritte sammeln, solange ein Auftrag läuft, und als einen Befehl schicken (gehaltene Taste). */
let acc = { dx: 0, dy: 0 };
let running = false;
export async function nudge(dx: number, dy: number) {
  acc = { dx: acc.dx + dx, dy: acc.dy + dy };
  if (running) return;
  running = true;
  try {
    while (acc.dx !== 0 || acc.dy !== 0) {
      const { dx: x, dy: y } = acc;
      acc = { dx: 0, dy: 0 };
      await execKernel("edit.nudge", `dx=${x};dy=${y}`);
    }
  } finally {
    running = false;
  }
}

/** F2: Text der Auswahl ändern (freier Text: Dialog „Text ändern“) oder das Kennzeichen des Geräts. */
export async function renameSelection() {
  const t = await edit.renameTarget();
  if (!t) {
    store.set({ message: "F2: Erst einen Text oder ein Gerät wählen." });
    return;
  }
  if (t.kind === "text") {
    store.set({ dialog: "text-edit", editText: { idx: t.idx, text: t.text } });
    return;
  }
  store.set({
    dialog: "form",
    form: { title: "Kennzeichen ändern", cmd: "dev.tag", action: "Übernehmen", hint: "Das Kennzeichen des gewählten Geräts; ohne Vorzeichen wird das Format des Projekts angewendet.", fields: [{ key: "tag", label: "Kennzeichen", kind: "text", value: t.text, bare: true }] },
  });
}

/** Mehrere Ziele eines Verweises: das Fenster „Springen zu“ liest sie von hier. */
let choices: LinkChoice[] = [];
export const linkChoices = () => choices;

/** Sprungbitte des Kerns umsetzen: Auswahl zeigen, Ansicht verschieben, Adresse öffnen oder Ziele zur Wahl stellen. */
export function applyGoto(g: Goto) {
  if (g.message) store.set({ message: g.message });
  if (g.url) {
    void edit.openUrl(g.url).catch((e) => store.set({ message: String(e) }));
    return;
  }
  if (g.choices.length) {
    choices = g.choices;
    openPanel("xlink.choose");
    return;
  }
  const sh = view.sheet;
  if (!sh) return;
  sh.setSelection(g.selection, g.page);
  store.set(selectionPatch(g.selection, g.page));
  if (g.focus) sh.focusOn(g.page, g.focus, g.flash);
  else if (g.scroll) sh.scrollToPage(g.page);
}

/** Nach einem Kernbefehl: wartende Sprungbitte abholen und umsetzen. */
export async function takeGoto() {
  const g = await edit.goto();
  if (g) applyGoto(g);
}

/** Erstes und letztes Blatt (Pos1, Ende). */
export function firstLastPage(last: boolean) {
  const pages = store.get().pages;
  const p = last ? pages[pages.length - 1] : pages[0];
  if (p) view.sheet?.scrollToPage(p.num);
}
