import { save } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { core } from "../../ipc";
import { csvName, excelArg } from "../ioLogic";
import { Modal, PathPick, Row } from "../../project/PageDialogs";
import { closePanel } from "../../shell/panels/index";
import { msg, run } from "./ioCommands";

export function ExcelPanel() {
  const [path, setPath] = useState("");
  const [err, setErr] = useState("");
  const pick = async () => {
    let def = "E-A-Liste.csv";
    try {
      def = csvName(await core.outputName(0, "csv"));
    } catch {
      /* the suggestion is only a help */
    }
    try {
      const p = await save({ title: "E/A-Liste speichern", defaultPath: def, filters: [{ name: "CSV (Excel)", extensions: ["csv"] }] });
      if (p) setPath(p);
    } catch (e) {
      setErr(msg(e));
    }
  };
  const go = async () => {
    const r = await run("io.excel", excelArg(path));
    if (!r.ok) return setErr(r.message);
    closePanel();
  };
  return (
    <Modal title="E/A-Liste für Excel" hint="CSV mit Semikolon, öffnet direkt in Excel." action={() => void go()} actionLabel="Exportieren" error={err} onClose={closePanel}>
      <Row label="Datei"><PathPick value={path} onPick={() => void pick()} /></Row>
    </Modal>
  );
}
