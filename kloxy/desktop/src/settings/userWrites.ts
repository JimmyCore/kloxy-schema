// Writing a setting of the user from the window. Most settings are one patch of the settings file; the colour scheme and the
// sheet colour also change the sheet design, as they do everywhere else in the program.

import { chooseScheme, type SchemeId } from "../commands/scheme";
import { changeSettings, setPaperChoice } from "../commands/settings";
import { userPatch } from "./windowLogic";

const SPECIAL: Record<string, (value: unknown) => Promise<unknown>> = {
  "ui.scheme": (v) => chooseScheme(v as SchemeId),
  "ui.paper": (v) => setPaperChoice(v as number),
};

export function writeUser(key: string, value: unknown): Promise<unknown> {
  return (SPECIAL[key] ?? ((v: unknown) => changeSettings(userPatch(key, v))))(value);
}
