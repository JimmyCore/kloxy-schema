// The window "Katalog pflegen" (cat.edit). The domain logic is in the core (`kxcore::catalog_edit`); here are only input
// and display. The window keeps its size in all views (list, edit, import), so nothing jumps.

import { Database } from "@phosphor-icons/react";
import { ICONS } from "../shell/icons";
import { CatalogEditPanel } from "./panels/CatalogEditPanel";

Object.assign(ICONS, { "cat.edit": Database });

export { CatalogEditPanel };
export { ImportWizard } from "./panels/ImportWizard";

export const CATALOG_PANELS = { "cat.edit": CatalogEditPanel };
