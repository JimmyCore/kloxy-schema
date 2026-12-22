// Sections of a single device: its fields, connections, contact mirror and cross references.

import type { InspectDetail } from "../../plant/ipc_structure";
import { showSymbol } from "../../plant/DeviceTree";
import { DeviceViews, linkByTag } from "./DeviceViews";
import { TextBox } from "./inputs";
import { coilText, fieldTip, fieldValue, isMonoField, pinRows, textArg } from "./inspectorLogic";
import { Field, PagedRows, Pair, ReadRow, Sec } from "./layout";
import { run } from "./run";

export function DeviceSections({ d, page }: { d: NonNullable<InspectDetail["device"]>; page: number }) {
  return (
    <>
      <Sec id="device" title="Gerät">
        {d.fields.map((f) => (
          <Field key={f.obj} label={f.label} tip={fieldTip(f.label)}>
            <TextBox label={f.label} mono={isMonoField(f.label)} value={fieldValue(f.label, f.text)} list={f.label === "Kennzeichen" && d.views?.part ? d.views.offer : undefined} onCommit={(v) => linkByTag(d.views, f.label, v) || run("obj.text", textArg(f.obj, page, v))} />
          </Field>
        ))}
        {d.project && (
          <Field label="Artikel" tip="Artikeltyp aus dem Artikelstamm">
            <TextBox label="Artikel" mono value={d.typ} placeholder="kein Artikel" onCommit={(v) => run("dev.type", `typ=${v.trim()}`)} />
          </Field>
        )}
        {d.lage && <ReadRow label="Lage" value={d.lage} mono />}
        {d.coil && <ReadRow label="Spule" value={coilText(d.coil)} mono />}
      </Sec>
      {d.views && <DeviceViews v={d.views} />}
      {d.pins.length > 0 && (
        <Sec id="pins" title="Anschlüsse" count={d.pins.length}>
          <PagedRows rows={pinRows(d.pins)} label="Anschlussnummern">{({ first, label, pins }) => (
            <Pair key={d.pins[first].obj} label={label} tip="Anschlussnummern in Symbolreihenfolge">
              {pins.map((p, k) => (
                <TextBox key={p.obj} label={`Anschluss ${first + k + 1}`} mono placeholder={String(first + k + 1)} value={p.text} onCommit={(v) => run("obj.text", textArg(p.obj, page, v))} />
              ))}
            </Pair>
          )}</PagedRows>
        </Sec>
      )}
      {d.slots.length > 0 && (
        <Sec id="mirror" title="Kontaktspiegel" count={d.slots.length}>
          <PagedRows rows={d.slots} label="Kontaktspiegel">{([k, t], i) => (
            <ReadRow key={i} label={k} value={t} mono />
          )}</PagedRows>
        </Sec>
      )}
      {d.links.length > 0 && (
        <Sec id="links" title="Verweise" count={d.links.length}>
          <PagedRows rows={d.links} label="Verweise">{(l, i) => (
            <button type="button" key={i} className="sg-row" title={`Springen: ${l.label}`} onClick={() => void showSymbol(l.page, l.sym)}>
              <span className="label sg-mono">→ {l.label}</span>
            </button>
          )}</PagedRows>
        </Sec>
      )}
    </>
  );
}
