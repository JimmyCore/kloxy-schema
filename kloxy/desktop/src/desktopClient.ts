import { invoke, type InvokeOptions } from "@tauri-apps/api/core";
import type { Commands } from "./commands.generated";

export function desktopClient<T = unknown, JsonResults = unknown>() {
  type Api = Commands<T>;
  return function call<K extends keyof Api>(
    name: K,
    ...params: Api[K][0] extends undefined ? [args?: undefined] : [args: Api[K][0], options?: InvokeOptions]
  ): Promise<K extends keyof JsonResults ? JsonResults[K] : Api[K][1]> {
    return invoke(name, params[0], params[1]);
  };
}
