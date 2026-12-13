import { useEffect, useRef, useState, type ReactNode } from "react";

export type MenuItem = { label: string; onClick: () => void; checked?: boolean } | "sep" | { heading: string };

/** Botón con menú desplegable. Esc o clic fuera lo cierran. */
export function Menu({ items, className, label, children, align = "left", up = false }: { items: MenuItem[]; className?: string; label?: string; children: ReactNode; align?: "left" | "right"; up?: boolean }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const out = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); setOpen(false); } };
    document.addEventListener("mousedown", out);
    document.addEventListener("keydown", key, true);
    return () => {
      document.removeEventListener("mousedown", out);
      document.removeEventListener("keydown", key, true);
    };
  }, [open]);
  return (
    <div className="dd" ref={ref}>
      <button className={className} aria-label={label} title={label} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        {children}
      </button>
      {open && (
        <div className={`dd-pop ${align}${up ? " up" : ""}`} role="menu">
          {items.map((it, i) =>
            it === "sep" ? <hr key={i} /> : "heading" in it ? <div key={i} className="dd-head">{it.heading}</div> : (
              <button key={i} role={it.checked === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={it.checked} onClick={() => { setOpen(false); it.onClick(); }}>
                <span className="dd-check">{it.checked ? "✓" : ""}</span>
                {it.label}
              </button>
            ),
          )}
        </div>
      )}
    </div>
  );
}
