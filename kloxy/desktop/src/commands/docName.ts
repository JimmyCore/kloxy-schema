// The name a schematic shows in the title and in messages.

/** The folder of the schematic without `.ewf` or `.kxs`; empty without a path. */
export const docName = (path: string | null | undefined): string => (path ? path.split(/[\\/]/).pop()!.replace(/\.(ewf|kxs)$/i, "") : "");
