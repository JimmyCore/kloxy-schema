import { invoke, type InvokeOptions } from "@tauri-apps/api/core";
import type { Commands } from "./commands.generated";

// Rust Option fields accept an omitted value on the wire.
type Payload<A> = A extends ArrayBuffer | Uint8Array ? A : {
  [P in keyof A as null extends A[P] ? never : P]: A[P]
} & {
  [P in keyof A as null extends A[P] ? P : never]?: A[P]
};

export function desktopClient<T = unknown, JsonResults = unknown>() {
  type Api = Commands<T>;
  return function call<K extends keyof Api>(
    name: K,
    ...params: Api[K][0] extends undefined ? [args?: undefined] : [args: Payload<Api[K][0]>, options?: InvokeOptions]
  ): Promise<K extends keyof JsonResults ? JsonResults[K] : Api[K][1]> {
    return invoke(name, params[0], params[1]);
  };
}
