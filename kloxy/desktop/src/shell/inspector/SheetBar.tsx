// Shown without a selection: one line about the sheet, with the way to its properties.

import { Sliders } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { structure, type PageProps } from "../../plant/ipc_structure";
import { openPageProps } from "../../plant/StructurePanels";
import { useUi } from "../../state";
import { sheetLine, sheetWhere } from "./inspectorLogic";

/** Title, plant, place, index and sheet kind live in the sheet properties. */
export function SheetBar() {
  const page = useUi((s) => s.page || s.pages[0]?.num || 0);
  const title = useUi((s) => s.pages.find((p) => p.num === (s.page || s.pages[0]?.num))?.title ?? "");
  const message = useUi((s) => s.message);
  const [props, setProps] = useState<PageProps | null>(null);
  useEffect(() => {
    if (!page) return setProps(null);
    let alive = true;
    void structure.pageProps(page).then((p) => alive && setProps(p)).catch(() => alive && setProps(null));
    return () => {
      alive = false;
    };
  }, [page, title, message]);
  if (!page) return null;
  const where = sheetWhere(props);
  return (
    <div className="sg-ins-head is-two">
      <div className="t">
        <b>Blatt {page}</b>
        <span className="what" title={title}>{sheetLine(title, where)}</span>
      </div>
      <span className="acts">
        <button type="button" className="sg-btn sg-btn--icon" title="Blatteigenschaften" aria-label="Blatteigenschaften" onClick={() => openPageProps(page)}>
          <Sliders size={16} />
        </button>
      </span>
    </div>
  );
}
