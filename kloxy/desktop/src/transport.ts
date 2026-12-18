// How the core is reached: page bytes, the fast lane for small frequent calls and the input answer with its
// fill-in of unchanged fields.

import { invoke } from "@tauri-apps/api/core";
import type { Commands } from "./commands.generated";
import type { Flags, InputEv, InputOut } from "./ipc";

/** How the binary answer arrived (ArrayBuffer = fast IPC channel, Array = JSON fallback). */
export let pageTransport = "";

export async function pageBytes(num: number): Promise<ArrayBuffer> {
  const r = await invoke<ArrayBuffer | Uint8Array | number[]>("page", { num });
  if (r instanceof ArrayBuffer) {
    pageTransport = "ArrayBuffer";
    return r;
  }
  if (r instanceof Uint8Array) {
    pageTransport = "Uint8Array";
    return r.buffer.slice(r.byteOffset, r.byteOffset + r.byteLength) as ArrayBuffer;
  }
  pageTransport = Array.isArray(r) ? "JSON-Array" : typeof r;
  return new Uint8Array(r as number[]).buffer;
}

/**
 * Fast lane for small, frequent calls: `window.__kxPost` from the main window's start script (`startup.rs`),
 * ~0.5 instead of ~3 ms per call. When it is missing (detached window) or does not answer the first call within a
 * second, everything goes through `invoke`. Large answers stay with `invoke`, where Tauri is faster.
 */
type Post = <T>(cmd: string, args: Record<string, unknown>) => Promise<T>;
let fastLane: Promise<Post | null> | null = null;

function probeFastLane(): Promise<Post | null> {
  const post = (window as unknown as { __kxPost?: Post }).__kxPost;
  if (!post) return Promise.resolve(null);
  const late = new Promise<null>((res) => setTimeout(() => res(null), 1000));
  return Promise.race([post<boolean>("bench_mode", {}).then(() => post, () => null), late]);
}

type FastApi = Pick<Commands<{
  InputEv: InputEv;
  "kxcore :: wire :: InputWire": InputWire;
  "kxcore :: FollowOut": { message: string; changed: number[]; gen: number; flags: Flags };
  "settings :: PinDot": { pt: [number, number]; connected: boolean };
}>, "input" | "take_follow" | "take_written" | "pin_overlay" | "locked_frames" | "loose_marks">;

export async function quick<K extends keyof FastApi>(cmd: K, args: FastApi[K][0]): Promise<FastApi[K][1]> {
  type T = FastApi[K][1];
  if (!fastLane) fastLane = probeFastLane();
  const post = await fastLane;
  return post ? post<T>(cmd, args ?? {}) : invoke<T>(cmd, args);
}

/**
 * Answer to an input over the bridge (`kxcore::draw::wire::InputWire`): large fields equal to the last answer come
 * empty and are listed in `same`. They are filled in here from the last answer, so the UI always sees the whole
 * answer. The core leaves fields out only when `have` is its last answer.
 */
type InputWire = InputOut & { seq: number; same: string[] };
let lastInput: InputWire | null = null;

export async function input(ev: InputEv): Promise<InputOut> {
  // fill in from exactly the answer whose number was sent (even if another came in the meantime)
  const prev = lastInput;
  const r = await quick("input", { ev, have: prev?.seq ?? 0 });
  if (prev) {
    for (const f of r.same) {
      if (f === "selection") r.selection = prev.selection;
      else if (f === "grips") r.grips = prev.grips;
      else if (f === "handles") r.handles = prev.handles;
      else if (f === "drag.hidden" && r.drag && prev.drag) r.drag.hidden = prev.drag.hidden;
    }
  }
  if (!lastInput || r.seq > lastInput.seq) lastInput = r;
  return r;
}
