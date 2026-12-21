import { useEffect, useState } from "react";
import { desktopClient } from "../../desktopClient";
import { view } from "../../state";
import { openPanel } from "../../shell/panels/open";
import { Btn } from "../projectUi";

const check = async (id: string) => (await import("../../commands/registry")).runCommand(id);

type Point = {
  kind: "point";
  id: string;
  key: string;
  io: string;
  signal: string;
  channels: { station: number; slot: number; module: string; channel: string; terminals: string[] }[];
  bus: string | null;
  address: string;
};
type Pin = { kind: "pin" | "port"; page: number; pin: number; name: string; connected: boolean; at?: [number, number] };
type Trace = { tag: string; plant: string; gaps: string[]; facts: (Point | Pin)[] };
const invoke = desktopClient<{ ObjectId: string }, { engineering_trace: Trace }>();

function describeGap(gap: string) {
  const labels: Record<string, string> = {
    aggregate: "Aggregat fehlt oder ist mehrdeutig",
    points: "Datenpunkte fehlen",
    ports: "Keine Prozessanschlüsse",
    pins: "Keine elektrischen Anschlüsse",
    schematic: "Schema nicht eindeutig",
  };
  if (gap.startsWith("binding:")) return "Zuordnung prüfen · " + gap.slice(8);
  if (gap.startsWith("port:")) return "Offener Prozessanschluss · " + gap.slice(5);
  if (gap.startsWith("pin:")) return "Offener Geräteanschluss · " + gap.slice(4);
  return labels[gap] ?? gap;
}
export function EquipmentTrace({ id, choose }: { id: string; choose: (id: string) => void }) {
  const [data, setData] = useState<Trace>();
  const [error, setError] = useState("");
  useEffect(() => {
    let sequence = 0;
    const read = () => {
      const ticket = ++sequence;
      setData(undefined);
      setError("");
      void invoke("engineering_trace", { source: id })
        .then((r) => {
          if (ticket === sequence) setData(r);
        })
        .catch((e) => {
          if (ticket === sequence) setError(String(e));
        });
    };
    read();
    window.addEventListener("kloxy-project", read);
    return () => {
      ++sequence;
      window.removeEventListener("kloxy-project", read);
    };
  }, [id]);
  if (error) return <p role="alert">{error}</p>;
  if (!data) return <p role="status">Verbindungen werden gelesen …</p>;
  return (
    <section aria-label="Verbindungen und Nachweise" style={{ maxHeight: 210, overflow: "auto" }}>
      <strong>
        {data.tag} · {id}
      </strong>
      {data.gaps.map((gap) => (
        <p key={gap}>{describeGap(gap)}</p>
      ))}
      {data.facts.map((f) =>
        f.kind === "point" ? (
          <div key={f.id}>
            <Btn onClick={() => choose(f.id)}>{f.key}</Btn> {f.io} {f.signal}
            {f.channels.map((c) => (
              <span key={[c.station, c.slot, c.channel].join("/")}>
                {" "}
                · Station {c.station} · Steckplatz {c.slot} · {c.module} · Kanal {c.channel} {c.terminals.join(", ")}
              </span>
            ))}
            {f.bus ? " · Bus " + f.bus + " " + f.address : !f.channels.length && " · Zuordnung offen"}
          </div>
        ) : (
          <Btn
            key={[f.kind, f.page, f.pin].join("/")}
            onClick={() => {
              if (f.at) {
                const [x, y] = f.at;
                view.sheet?.focusOn(f.page, f.at, [x - 10, y - 10, x + 10, y + 10]);
              } else view.sheet?.scrollToPage(f.page);
            }}
          >
            {f.kind === "pin" ? "Elektro" : "Prinzip"} · Blatt {f.page} · {f.name || f.pin}
            {f.connected ? "" : " · offen"}
          </Btn>
        ),
      )}
      <div>
        <Btn onClick={() => void check("check.devices")}>Geräte prüfen</Btn>
        <Btn onClick={() => void check("check.pipes")}>Rohrnetz prüfen</Btn>
        <Btn onClick={() => openPanel("proj.revisions")}>Ausgabestand prüfen</Btn>
      </div>
    </section>
  );
}
