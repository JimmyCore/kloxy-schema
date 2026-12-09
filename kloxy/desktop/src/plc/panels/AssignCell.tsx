import { nextCell } from "../plcLogic";

/** An editable field: Enter or leaving takes it, Esc discards, Enter jumps one row on (Shift: back). */
export function Cell({ value, col, row, placeholder, onCommit }: { value: string; col: string; row: string; placeholder?: string; onCommit: (v: string) => void }) {
  return (
    <input
      key={value}
      className="sps-cell"
      defaultValue={value}
      placeholder={placeholder}
      data-col={col}
      data-row={row}
      aria-label={`${col} ${row}`}
      onBlur={(e) => {
        const v = e.target.value.trim();
        if (v !== value) onCommit(v);
      }}
      onKeyDown={(e) => {
        const el = e.currentTarget;
        if (e.key === "Escape") {
          el.value = value;
          el.blur();
        } else if (e.key === "Enter" || e.key === "ArrowDown" || e.key === "ArrowUp") {
          e.preventDefault();
          const all = [...document.querySelectorAll<HTMLInputElement>(`.sps-table input[data-col="${col}"]`)];
          const i = nextCell(all.indexOf(el), e.key, e.shiftKey);
          el.blur();
          all[i]?.focus();
          all[i]?.select();
        }
      }}
    />
  );
}
