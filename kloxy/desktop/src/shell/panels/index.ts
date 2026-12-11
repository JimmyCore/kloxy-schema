// Eigene Fenster für Befehle mit mehr als einem Formular. Ein Eintrag je Fenster; geöffnet wird mit
// `openPanel("name")`. Jedes Fenster ist eine React-Komponente ohne Eigenschaften, schliesst sich mit `closePanel()`
// und ruft Befehle über `execKernel` oder Tauri-Befehle aus `ipc.ts` auf.

import type { ComponentType } from "react";
import { AGENT_PANELS } from "../../ai/AgentPanels";
import { ARTICLE_PANELS } from "../../catalog/ArticlePanels";
import { CABINET_PANELS } from "../../cabinet/CabinetPanels";
import { CATALOG_PANELS } from "../../catalog/CatalogPanels";
import { SYMBOL_PANELS } from "../../symbols/SymbolEditPanel";
import { CHECK_PANELS } from "../../check/CheckPanels";
import { IO_PRINCIPLE_PANELS } from "../../plant/IoPrinciplePanels";
import { store } from "../../state";
import { CompanyPanel, ProjectDataPanel, SettingsPanel, TranslatePanel } from "../../project/ProjectPanels";
import { AddressBookPanel } from "../../project/panels/AddressBookPanel";
import { AttributesPanel } from "../../project/panels/AttributesPanel";
import { OffersPanel } from "../../project/panels/OffersPanel";
import { DocumentsPanel } from "../../project/panels/DocumentsPanel";
import { BuildingsPanel } from "../../project/panels/BuildingsPanel";
import { RevisionsPanel } from "../../project/RevListPanels";
import { STRUCTURE_PANELS } from "../../plant/StructurePanels";
import { SEARCH_PANELS } from "../../search/SearchPanels";
import { SETTINGS_PANELS } from "../../settings/SettingsPanels";
import { SYMBOL_IO_PANELS } from "../../symbols/SymbolIoPanels";
import { LIST_EDITOR_PANELS } from "../../lists/ListEditorPanel";

export const PANELS: Record<string, ComponentType> = {};

// Projekt-Gruppe (ProjectPanels.tsx, RevListPanels.tsx)
Object.assign(PANELS, { "proj.data": ProjectDataPanel, "proj.company": CompanyPanel, "proj.addressbook": AddressBookPanel, "proj.buildings": BuildingsPanel, "proj.attributes": AttributesPanel, "proj.offers": OffersPanel, "proj.documents": DocumentsPanel, "proj.translate": TranslatePanel, "proj.settings": SettingsPanel, "proj.revisions": RevisionsPanel });

// Listen-Editor (ListEditorPanel.tsx)
Object.assign(PANELS, LIST_EDITOR_PANELS);

// SPS-E/A und Prinzip (IoPrinciplePanels.tsx)
Object.assign(PANELS, IO_PRINCIPLE_PANELS);

// Katalog pflegen und Symbol-Editor (CatalogPanels.tsx)
Object.assign(PANELS, CATALOG_PANELS);
Object.assign(PANELS, SYMBOL_PANELS);
Object.assign(PANELS, SYMBOL_IO_PANELS);

// Suchen/Ersetzen und Wahl eines Verweisziels (SearchPanels.tsx)
Object.assign(PANELS, SEARCH_PANELS);

// Agentenverwaltung (AgentPanels.tsx)
Object.assign(PANELS, AGENT_PANELS);

// Schaltschrank, Auswertungen, Makros (CabinetPanels.tsx) und Artikel (ArticlePanels.tsx)
Object.assign(PANELS, CABINET_PANELS);
Object.assign(PANELS, ARTICLE_PANELS);

// Anlage, Blatt-Eigenschaften, Ebenen, zuletzt geöffnet (StructurePanels.tsx)
Object.assign(PANELS, STRUCTURE_PANELS);

// Einstellungen, Tastenübersicht, Typical, Aggregat umbenennen, Ordner der Blätter (SettingsPanels.tsx)
Object.assign(PANELS, SETTINGS_PANELS);

// Prüfen und Simulation: Kennbuchstaben, Firmenstandard, Schema einschalten, Revisionen im Blatt (CheckPanels.tsx)
Object.assign(PANELS, CHECK_PANELS);

export const openPanel =(name: string) => store.set({ panel: name });
export const closePanel = () => store.set({ panel: null });
