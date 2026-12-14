// Sheet management: new sheet, move, remove, insert from another schematic, new project, texts, forms.
// Every dialog has one main action; errors of the core show in the dialog and nothing changes then. Each dialog is one
// file in `dialogs/`; this file picks the open one and keeps the exports that other windows use.

import { useUi } from "../state";
import { Choose } from "./dialogs/Choose";
import { close, Modal, PathPick, Row } from "./dialogs/common";
import { EditText } from "./dialogs/EditText";
import { FormDialog } from "./dialogs/FormDialog";
import { FieldNew, FormAreas, FormNew, FormPaths } from "./dialogs/FormDialogs";
import { Gate } from "./dialogs/Gate";
import { InsertPage } from "./dialogs/InsertPage";
import { MovePage } from "./dialogs/MovePage";
import { NewProject } from "./dialogs/NewProject";
import { NewText } from "./dialogs/NewText";
import { RemovePage } from "./dialogs/RemovePage";
import { SetForm } from "./dialogs/SetForm";
import { Unsaved } from "./dialogs/Unsaved";
import { parsePages } from "./pageDialogsLogic";
import { NewSheet, SaveTemplate } from "./TemplateDialogs";

export { close, Modal, parsePages, PathPick, Row };

export function PageDialogs() {
  const d = useUi((s) => s.dialog);
  switch (d) {
    case "page-new": return <NewSheet />;
    case "template-save": return <SaveTemplate />;
    case "page-move": return <MovePage />;
    case "page-remove": return <RemovePage />;
    case "page-form": return <SetForm />;
    case "field-new": return <FieldNew />;
    case "form-new": return <FormNew />;
    case "form-paths": return <FormPaths />;
    case "form-areas": return <FormAreas />;
    case "page-insert": return <InsertPage />;
    case "project-new": return <NewProject />;
    case "text-new": return <NewText />;
    case "text-edit": return <EditText />;
    case "unsaved": return <Unsaved />;
    case "choose": return <Choose />;
    case "form": return <FormDialog />;
    case "gate": return <Gate />;
    default: return null;
  }
}
