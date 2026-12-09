import { useState } from "react";
import { refreshMarks } from "../../commands/check";
import { proj } from "../../project/ipc";
import { checkUi, useCheckUi } from "../../sheet";
import { fmtDate } from "../checkLogic";
import { store } from "../../state";
import { Row } from "../../project/PageDialogs";
import { closePanel } from "../../shell/panels/index";
import { Btn, Note, useAction, Win } from "../../project/projectUi";

export function RevAskPanel() {
  const ask = useCheckUi((s) => s.ask);
  const [title, setTitle] = useState("");
  const { err, busy, run } = useAction();
  if (!ask) return null;
  const begin = () =>
    run(async () => {
      const r = await proj.revNew(title.trim());
      store.set({ message: r.message });
      checkUi.set({ ask: null });
      closePanel();
      await refreshMarks();
    });
  const later = () => {
    checkUi.set({ ask: null });
    closePanel();
  };
  return (
    <Win
      title="Freigegebenes Schema"
      width={520}
      error={err}
      onClose={later}
      footer={
        <>
          <Btn onClick={later} title="Das Schema nur ansehen: Änderungen werden nicht erfasst">Nur ansehen</Btn>
          <Btn primary disabled={busy} onClick={() => void begin()}>{`Revision ${ask.next_index} beginnen`}</Btn>
        </>
      }
    >
      <Note>{`Dieses Schema ist freigegeben (Index ${ask.last_index}, ${fmtDate(ask.last_date)}). Wer es ändert, ohne eine neue Revision zu beginnen, ändert den freigegebenen Stand.`}</Note>
      {ask.differs > 0 && <Note>{`Seit der Freigabe wurden schon ${ask.differs} Änderungen gemacht, die in keiner Revision stehen. Sie kommen in die neue Revision.`}</Note>}
      <Row label="Text">
        <input className="sg-input" autoFocus value={title} placeholder="Was wird geändert?" aria-label="Text der Revision" onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void begin()} />
      </Row>
    </Win>
  );
}
