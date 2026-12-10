import { execKernel } from "../../commands/registry";

/** Runs a kernel command with its argument (one undo step). */
export const run = (id: string, arg: string) => void execKernel(id, arg);
