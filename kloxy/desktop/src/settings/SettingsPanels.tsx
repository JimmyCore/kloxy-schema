// Windows for the settings (Ctrl+,), the key list (F1), insert typical, rename aggregate and the folder tree of the
// sheets. Each window is one file in `panels/`; the domain logic is in the core (`kxcore::{settings, plantcmd}`) and in
// `settingsLogic.ts`.
//
// Settings apply at once (no save button) and live in `%APPDATA%\SchemaGPT\einstellungen.json`.

import { FolderSimple, GearSix, Keyboard, PencilSimpleLine, Stack } from "@phosphor-icons/react";
import { ICONS } from "../shell/icons";
import { FoldersPanel } from "./panels/FoldersPanel";
import { KeysPanel } from "./panels/KeysPanel";
import { RenamePanel } from "./panels/RenamePanel";
import { SettingsPanel } from "./panels/SettingsPanel";
import { openTypical, TypicalPanel } from "./panels/TypicalPanel";

export { FoldersPanel, KeysPanel, openTypical, RenamePanel, SettingsPanel, TypicalPanel };

// icons of the new commands (the table in icons.tsx does not know them)
Object.assign(ICONS, { "app.settings": GearSix, "app.keys": Keyboard, "pr.typical": Stack, "pr.rename": PencilSimpleLine, "proj.folders": FolderSimple });

export const SETTINGS_PANELS = { "app.settings": SettingsPanel, "app.keys": KeysPanel, "pr.typical": TypicalPanel, "pr.rename": RenamePanel, "proj.folders": FoldersPanel };
