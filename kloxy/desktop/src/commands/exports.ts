// Output of the check commands: SVG of a sheet and the revision PDF.

import { save } from "@tauri-apps/plugin-dialog";
import { check } from "../check/ipc";
import { core } from "../ipc";
import { curPage, hasDoc, say } from "./checkCommon";

async function guard(f: () => Promise<void>) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  try {
    await f();
  } catch (e) {
    say(String(e));
  }
}

/** The sheet in the middle of the view as SVG. */
export const exportSvg = () =>
  guard(async () => {
    const page = curPage();
    const path = await save({ title: "SVG speichern", defaultPath: await core.outputName(page, "svg"), filters: [{ name: "SVG", extensions: ["svg"] }] });
    if (!path) return;
    await check.exportSvg(path, page);
    say(`SVG gespeichert (Blatt ${page}): ${path}`);
  });

/** Revision PDF: change list and the changed sheets with clouds (open revision, otherwise the last released one). */
export const exportRevPdf = (id?: string) =>
  guard(async () => {
    const path = await save({ title: "Revisions-PDF speichern", defaultPath: await check.revPdfName(id), filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!path) return;
    say("Revisions-PDF wird erstellt …");
    const [n, index] = await check.exportRevPdf(path, id);
    say(`Revisions-PDF (Index ${index}): ${n} Seiten → ${path}`);
  });
