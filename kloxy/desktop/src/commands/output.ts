// Ausgabe: PDF, DXF, Drucken. Dateiwahl in der Oberfläche, Schreiben im Kern.

import { save } from "@tauri-apps/plugin-dialog";
import { core } from "../ipc";
import { store } from "../state";
import { gated } from "./gate";

const say = (message: string) => store.set({ message });

function curPage(): number {
  return store.get().page || store.get().pages[0]?.num || 0;
}

async function guard(f: () => Promise<void>) {
  if (!store.get().docName) return say("Kein Schema geöffnet.");
  try {
    await f();
  } catch (e) {
    say(String(e));
  }
}

/** PDF: alle Blätter (`all`) oder das Blatt in der Mitte der Ansicht. */
export const exportPdf = (all: boolean) =>
  guard(async () => {
    const page = all ? 0 : curPage();
    const path = await save({ title: "PDF speichern", defaultPath: await core.outputName(page, "pdf"), filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!path) return;
    await gated(async (reason) => {
      say("PDF wird erstellt …");
      const n = await core.exportPdf(path, page, reason);
      say(`PDF gespeichert (${n} ${n === 1 ? "Blatt" : "Blätter"}): ${path}`);
    });
  });

export const exportDxf = () =>
  guard(async () => {
    const page = curPage();
    const path = await save({ title: "DXF speichern", defaultPath: await core.outputName(page, "dxf"), filters: [{ name: "DXF", extensions: ["dxf"] }] });
    if (!path) return;
    await core.exportDxf(path, page);
    say(`DXF gespeichert (Blatt ${page}): ${path}`);
  });

/** Drucken: PDF im Standardprogramm öffnen, dort drucken. */
export const printPdf = (all: boolean) =>
  guard(async () => {
    await gated(async (reason) => {
      await core.printPdf(all ? 0 : curPage(), reason);
      say("PDF im Standardprogramm geöffnet. Dort drucken.");
    });
  });
