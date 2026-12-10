// Module hook for tests: source files import each other without extension (as the bundler wants it); node needs `.ts`.
// A test registers it with `register("./tsResolve.mjs", import.meta.url)` and then imports the module under test dynamically.

export async function resolve(specifier, context, next) {
  try {
    return await next(specifier, context);
  } catch (e) {
    if (e?.code === "ERR_MODULE_NOT_FOUND" && specifier.startsWith(".")) {
      for (const ext of [".ts", ".tsx"]) {
        try {
          return await next(specifier + ext, context);
        } catch {
          // try the next extension
        }
      }
    }
    throw e;
  }
}
