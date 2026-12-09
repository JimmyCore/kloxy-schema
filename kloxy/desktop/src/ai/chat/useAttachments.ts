// Attachments of the chat: files from the dialog, pasted or dragged in (Tauri gives the paths of dragged files).

import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState, type RefObject } from "react";
import { store } from "../../state";
import { syncAi } from "../sync";
import { chat, type ChatOptions, type ChatSession } from "../ipc_chat";

const FILE_FILTER = ["pdf", "png", "jpg", "jpeg", "gif", "webp", "txt", "csv", "tsv", "md", "json", "xml", "xlsx"];
const MAX_BLOB = 20 * 1024 * 1024;
/** Shown when attaching is not possible (agent without AI or switched off in the settings). */
export const ATTACH_REFUSED = "Anhänge sind hier nicht möglich (Agent ohne KI oder in den Einstellungen ausgeschaltet).";

/** Attach actions of one task; `root` is the chat area that files may be dropped on, `onError` shows a message. */
export function useAttachments(session: ChatSession | undefined, opts: ChatOptions | null, root: RefObject<HTMLDivElement | null>, onError: (m: string) => void) {
  const [dragging, setDragging] = useState(false);
  const attachPaths = async (paths: string[]) => {
    if (!session || paths.length === 0) return;
    try {
      const r = await chat.attachPaths(session.id, paths);
      onError(r.errors.join("\n"));
    } catch (e) {
      onError(String(e));
    }
    void syncAi();
  };
  const attachBlobs = async (blobs: File[]) => {
    if (!session) return;
    const errs: string[] = [];
    for (const f of blobs) {
      if (f.size > MAX_BLOB) {
        errs.push(`„${f.name || "Datei"}“ ist zu gross (${(f.size / 1048576).toFixed(1)} MB, höchstens 20 MB).`);
        continue;
      }
      try {
        await chat.attachBytes(session.id, f.name || "Bild aus der Zwischenablage.png", new Uint8Array(await f.arrayBuffer()));
      } catch (e) {
        errs.push(String(e));
      }
    }
    onError(errs.join("\n"));
    void syncAi();
  };
  const pickFiles = async () => {
    try {
      const sel = await open({ multiple: true, title: "Datei anhängen", filters: [{ name: "Datenblätter, Bilder, Listen", extensions: FILE_FILTER }, { name: "Alle Dateien", extensions: ["*"] }] });
      await attachPaths(Array.isArray(sel) ? sel : sel ? [sel] : []);
    } catch (e) {
      onError(String(e));
    }
  };
  const detach = (i: number) => {
    if (!session) return;
    void chat.detach(session.id, i).catch((e) => onError(String(e))).finally(() => void syncAi());
  };
  // the drag listener lives as long as the panel: the latest values through refs
  const attachRef = useRef(attachPaths);
  attachRef.current = attachPaths;
  const canAttach = !!opts?.attachments;
  const canAttachRef = useRef(canAttach);
  canAttachRef.current = canAttach;
  const errorRef = useRef(onError);
  errorRef.current = onError;
  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    try {
      void getCurrentWebview()
        .onDragDropEvent((ev) => {
          const p = ev.payload;
          // only over the chat area and without an open window (dialog, panel); otherwise the drop belongs to the window behind
          const over = () => {
            const r = root.current?.getBoundingClientRect();
            if (!r || !("position" in p)) return false;
            const x = p.position.x / window.devicePixelRatio;
            const y = p.position.y / window.devicePixelRatio;
            const s = store.get();
            return !s.dialog && !s.panel && !document.querySelector('[role="dialog"]') && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
          };
          if (p.type === "enter" || p.type === "over") setDragging(over());
          else if (p.type === "leave") setDragging(false);
          else {
            setDragging(false);
            if (!over()) return;
            if (!canAttachRef.current) errorRef.current(ATTACH_REFUSED);
            else void attachRef.current(p.paths);
          }
        })
        .then((u) => (dead ? u() : (un = u)))
        .catch(() => undefined);
    } catch {
      // without Tauri (preview in the browser) there is no dragging of files
    }
    return () => {
      dead = true;
      un?.();
    };
  }, []);
  return { dragging, canAttach, attachBlobs, pickFiles, detach };
}
