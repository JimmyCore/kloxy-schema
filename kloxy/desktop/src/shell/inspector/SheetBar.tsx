// Without a selection show the current sheet and its location.

import { ArrowUpRight } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { structure, type PageProps } from "../../plant/ipc_structure";
import { openPageProps } from "../../plant/StructurePanels";
import { useUi } from "../../state";
import { sheetWhere } from "./inspectorLogic";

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
  const current = props?.num === page ? props : null;
  const where = sheetWhere(current);
  return (
    <div className="pn-properties">
      <dl>
        <dt>Blatt</dt><dd className="sg-mono">{page}</dd>
        {title && <><dt>Titel</dt><dd title={title}>{title}</dd></>}
        {where && <><dt>Kennung</dt><dd className="sg-mono" title={where}>{where}</dd></>}
        {current?.plant_name && <><dt>Anlage</dt><dd title={current.plant_name}>{current.plant_name}</dd></>}
      </dl>
      <button type="button" className="pn-link" onClick={() => openPageProps(page)}>
        Blatteigenschaften <ArrowUpRight size={14} />
      </button>
    </div>
  );
}
