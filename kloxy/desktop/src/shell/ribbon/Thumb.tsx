// Symbol picture for the ribbon and the symbol pickers.

import { useEffect, useRef } from "react";
import { blit, symbolBitmap, symbolBitmapNow } from "../../symbols/symbolThumb";

/** Symbol as a picture (in the interface's text colour), from the cache of the preview bitmaps. */
export function Thumb({ id, size }: { id: string; size: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const cv = ref.current;
    if (!cv) return;
    const now = symbolBitmapNow(id, size);
    if (now !== undefined) {
      blit(cv, now);
      return;
    }
    let alive = true;
    void symbolBitmap(id, size).then((b) => {
      if (alive && ref.current) blit(ref.current, b);
    });
    return () => {
      alive = false;
    };
  }, [id, size]);
  return <canvas ref={ref} aria-hidden="true" />;
}
