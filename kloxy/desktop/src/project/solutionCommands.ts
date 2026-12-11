// Making a project file for the open schematic or joining it to one, from the ribbon and the command line.

import { open as openFile } from "@tauri-apps/plugin-dialog";
import { proj } from "./ipc";
import { afterChange } from "./projectUi";
import { refreshProject } from "./sync";

/** Projektdatei (.kxp) für das offene Schema anlegen. */
export async function projectCreate() {
  await afterChange(await proj.create());
  refreshProject();
}

/** Das offene Schema in ein bestehendes Projekt aufnehmen. */
export async function projectJoin() {
  const file = await openFile({ title: "Projekt wählen", filters: [{ name: "kloxy-Projekt", extensions: ["kxp"] }] });
  if (typeof file !== "string") return;
  await afterChange(await proj.addTo(file));
  refreshProject();
}
