// Section "Text" of a free text: content, font size and alignment.

import { TextAlignCenter, TextAlignLeft, TextAlignRight } from "@phosphor-icons/react";
import type { InspectDetail } from "../../plant/ipc_structure";
import { NumBox, TextArea } from "./inputs";
import { fmt, styleArg, textArg } from "./inspectorLogic";
import { Field, IconSeg, Pair, Sec } from "./layout";
import { run } from "./run";

const JUST: { v: number; Icon: typeof TextAlignLeft; tip: string }[] = [
  { v: 0, Icon: TextAlignLeft, tip: "Linksbündig" },
  { v: 1, Icon: TextAlignCenter, tip: "Zentriert" },
  { v: 2, Icon: TextAlignRight, tip: "Rechtsbündig" },
];

export function TextSection({ d, text }: { d: InspectDetail; text: NonNullable<InspectDetail["text"]> }) {
  return (
    <Sec id="text" title="Text">
      <Field label="Inhalt" top>
        <TextArea label="Text" value={text.text} onCommit={(v) => run("obj.text", textArg(text.obj, d.page, v))} />
      </Field>
      <Pair label="Grösse" tip="Schriftgrösse">
        <NumBox prefix="" label="Schriftgrösse" value={text.size} min={4} max={72} step={0.25} decimals={1} suffix="pt" onCommit={(v) => run("obj.style", styleArg(d, "tsize", fmt(v, 2)))} />
      </Pair>
      <Field label="Ausrichtung">
        <IconSeg label="Textausrichtung" items={JUST.map(({ v, Icon, tip }) => ({ key: v, tip, icon: <Icon size={16} />, on: text.just === v, run: () => run("obj.style", styleArg(d, "tjust", v)) }))} />
      </Field>
    </Sec>
  );
}
