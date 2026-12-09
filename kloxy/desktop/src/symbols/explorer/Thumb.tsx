import { useEffect, useRef } from "react";
import { blit, symbolBitmap, symbolBitmapNow } from "../symbolThumb";

/** Thumbnail of a symbol (cached bitmap, drawn once it is there). */
export function Thumb({ id, size }: { id: string; size: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let alive = true;
    const cv = ref.current;
    if (!cv) return;
    const now = symbolBitmapNow(id, size, size >= 64);
    if (now !== undefined) {
      if (now) blit(cv, now);
      return;
    }
    cv.getContext("2d")?.clearRect(0, 0, cv.width, cv.height);
    void symbolBitmap(id, size, size >= 64).then((b) => {
      if (alive && b && ref.current) blit(ref.current, b);
    });
    return () => {
      alive = false;
    };
  }, [id, size]);
  return <canvas ref={ref} className={size >= 64 ? "se-preview-img" : "se-thumb"} style={{ width: size, height: size }} aria-hidden="true" />;
}
