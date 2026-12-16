// Opening the sheet properties and the template dialog from the sheet list, the inspector and commands.

import { openPanel } from "../../shell/panels/open";
import { store } from "../../state";

/** Open the properties of sheet `page`. */
export function openPageProps(page: number) {
  store.set({ dialogPage: page });
  openPanel("sheet.props");
}

/** Save the sheet as a template in the company folder `Vorlagen` (folder and name in the dialog). */
export async function savePageTemplate(page: number) {
  store.set({ dialog: "template-save", dialogPage: page });
}

/** Window with the properties of the sheet shown (command `sheet.props`). */
export const openCurrentPageProps = () => openPageProps(store.get().page || store.get().pages[0]?.num || 0);
