// Compile-only assertions for the generated desktop boundary.
import type { Commands } from "./commands.generated";

type Assert<T extends true> = T;
type Draft = { plant: string };
type Api = Commands<{ FunctionDraft: Draft }>;
type Save = Api["function_save"][0];

export type CommandContract = [
  Assert<{ draft: Draft } extends Save ? true : false>,
  Assert<{} extends Save ? false : true>,
  Assert<{ draft: number } extends Save ? false : true>,
  Assert<{ draft: Draft } extends Commands<unknown>["function_save"][0] ? false : true>,
  Assert<{} extends Api["function_book"][0] ? true : false>,
  Assert<{ product: string; at: [number, number] } extends Api["device_assign_article"][0] ? false : true>,
  Assert<{ draft: null } extends Api["function_book"][0] ? true : false>,
];
