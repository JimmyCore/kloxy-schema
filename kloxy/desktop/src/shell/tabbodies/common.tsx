import { view } from "../../state";

export function Empty({ text }: { text: string }) {
  return <div className="sg-muted" style={{ padding: "12px", lineHeight: "18px" }}>{text}</div>;
}

export function jump(page: number) {
  if (page > 0) view.sheet?.scrollToPage(page);
}
