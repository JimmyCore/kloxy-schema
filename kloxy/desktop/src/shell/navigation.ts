/** Navigation wraps within the current row or menu. */
export function navigationIndex(key: string, index: number, length: number, axis: "horizontal" | "vertical"): number | null {
  if (!length) return null;
  if (key === "Home") return 0;
  if (key === "End") return length - 1;
  if (key === (axis === "horizontal" ? "ArrowRight" : "ArrowDown")) return (index + 1) % length;
  if (key === (axis === "horizontal" ? "ArrowLeft" : "ArrowUp")) return index <= 0 ? length - 1 : index - 1;
  return null;
}
