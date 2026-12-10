// Dialog "Blatt einsetzen": take a sheet with its devices from another schematic.

import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { applyPages } from "../../commands/open";
import { core } from "../../ipc";
import { insertDisabled, num } from "../pageDialogsLogic";
import { close, Modal, PathPick, Row } from "./common";

export function InsertPage() {
  const [src, setSrc] = useState("");
  const [list, setList] = useState<[number, string][]>([]);
  const [srcNum, setSrcNum] = useState(0);
  const [n, setN] = useState("");
  const [title, setTitle] = useState("");
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.pageDefaults().then(([, next]) => setN(String(next)));
  }, []);
  const pick = async () => {
    const p = await open({ directory: true, multiple: false, title: "Schema wählen (Ordner .ewf)" });
    if (!p || Array.isArray(p)) return;
    try {
      const pages = await core.pagesOf(p);
      setSrc(p);
      setList(pages);
      setSrcNum(pages[0]?.[0] ?? 0);
      setTitle(pages[0]?.[1] ?? "");
      setErr("");
    } catch (e) {
      setErr(String(e));
    }
  };
  const go = async () => {
    try {
      const r = await core.pageInsert(num(n), src, srcNum, title);
      applyPages(r.info, num(n), r.message);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title="Blatt einsetzen" hint="Das Blatt wird mit seinen Geräten übernommen." action={() => void go()} actionLabel="Einsetzen" disabled={insertDisabled(n, src, srcNum)} error={err} onClose={close}>
      <Row label="Schema"><PathPick value={src} onPick={() => void pick()} /></Row>
      {list.length > 0 && (
        <Row label="Blatt">
          <select
            className="sg-input"
            value={srcNum}
            aria-label="Quellblatt"
            onChange={(e) => {
              const v = parseInt(e.target.value, 10);
              setSrcNum(v);
              setTitle(list.find((p) => p[0] === v)?.[1] ?? "");
            }}
          >
            {list.map(([k, t]) => (
              <option key={k} value={k}>{k}  {t}</option>
            ))}
          </select>
        </Row>
      )}
      <Row label="Neue Nummer"><input className="sg-input sg-mono" value={n} onChange={(e) => setN(e.target.value)} aria-label="Neue Nummer" /></Row>
      <Row label="Titel"><input className="sg-input" value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Titel" /></Row>
    </Modal>
  );
}
