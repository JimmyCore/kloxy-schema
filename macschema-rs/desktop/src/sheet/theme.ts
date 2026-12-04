// Schrift der Oberfläche für Beschriftungen im Blatt (aus den Tokens des Designsystems, tokens.css).
// Die Farben des Blatts stehen in `sheetTheme.ts`.

export function readUiFont(): string {
  try {
    return getComputedStyle(document.documentElement).getPropertyValue("--font-ui").trim() || "'Segoe UI', sans-serif";
  } catch {
    return "'Segoe UI', sans-serif";
  }
}
