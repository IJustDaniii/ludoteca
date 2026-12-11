import { useEffect, useRef, type ReactNode } from "react";
import type { Game, Platform } from "../types";
import { useStore } from "../store";
import { Icon } from "./Icon";
import { useRemoteImage } from "../lib/remoteImage";

export function PlatformBadge({ platform, label = false }: { platform: Platform; label?: boolean }) {
  const { t } = useStore();
  const name = t(`platform.${platform}`);
  return (
    <span className={`pbadge p-${platform}`} title={name}>
      <span aria-hidden="true">{name[0]}</span>
      {label ? <span className="pbadge-label">{name}</span> : <span className="sr-only">{name}</span>}
    </span>
  );
}

export function Cover({ game, big = false }: { game: Game; big?: boolean }) {
  // Orden: imagen propia → imagen de la tienda (caché, bajada solo al verla) → portada generada.
  const { demo } = useStore();
  const remote = useRemoteImage(game.id, "cover", !game.cover && game.remote && !demo);
  const src = game.cover ?? remote;
  const h = game.hue;
  return (
    <div
      className={`cover${big ? " cover-big" : ""}`}
      style={{ background: `linear-gradient(160deg, hsl(${h} 55% 40%), hsl(${(h + 50) % 360} 60% 16%))` }}
    >
      {src ? <img src={src} alt="" loading="lazy" decoding="async" draggable={false} /> : <span className="cover-title">{game.title}</span>}
    </div>
  );
}

export function ProgressBar({ value, label }: { value: number; label?: string }) {
  return (
    <div className="progress" role="progressbar" aria-valuenow={value} aria-valuemin={0} aria-valuemax={100} aria-label={label}>
      <div className="progress-fill" style={{ width: `${Math.min(100, Math.max(0, value))}%` }} />
    </div>
  );
}

export function StateView({
  kind,
  title,
  text,
  actions,
}: {
  kind: "empty" | "loading" | "error";
  title: string;
  text?: string;
  actions?: ReactNode;
}) {
  return (
    <div className={`state state-${kind}`} role={kind === "error" ? "alert" : "status"}>
      {kind === "loading" ? <div className="spinner" aria-hidden="true" /> : <div className="state-icon"><Icon name={kind === "error" ? "x" : "library"} size={28} /></div>}
      <h2>{title}</h2>
      {text && <p className="muted">{text}</p>}
      {actions && <div className="state-actions">{actions}</div>}
    </div>
  );
}

export function SkeletonGrid() {
  return (
    <div className="skeleton-grid" aria-hidden="true">
      {Array.from({ length: 18 }, (_, i) => (
        <div key={i} className="skeleton" />
      ))}
    </div>
  );
}

export function Toasts() {
  const { toasts } = useStore();
  return (
    <div className="toasts" aria-live="polite">
      {toasts.map((x) => (
        <div key={x.id} className="toast">
          {x.message}
        </div>
      ))}
    </div>
  );
}

/** Diálogo modal accesible: Esc cierra, el foco queda dentro y vuelve al elemento anterior al cerrarse. */
export function Modal({ title, onClose, children, footer, wide = false }: { title: string; onClose: () => void; children: ReactNode; footer?: ReactNode; wide?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const first = ref.current?.querySelector<HTMLElement>("input, select, textarea, button:not(.icon-btn)");
    first?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      } else if (e.key === "Tab" && ref.current) {
        const f = [...ref.current.querySelectorAll<HTMLElement>("a[href], button:not(:disabled), input:not(:disabled), select, textarea")];
        if (!f.length) return;
        const a = f[0];
        const z = f[f.length - 1];
        if (e.shiftKey && document.activeElement === a) {
          e.preventDefault();
          z.focus();
        } else if (!e.shiftKey && document.activeElement === z) {
          e.preventDefault();
          a.focus();
        }
      }
    };
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("keydown", onKey, true);
      prev?.focus();
    };
  }, [onClose]);
  return (
    <div className="modal-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div ref={ref} className={`modal${wide ? " wide" : ""}`} role="dialog" aria-modal="true" aria-label={title}>
        <div className="modal-head">
          <h2>{title}</h2>
          <button className="icon-btn" aria-label="Cerrar" onClick={onClose}><Icon name="x" size={16} /></button>
        </div>
        <div className="modal-body">{children}</div>
        {footer && <div className="modal-foot">{footer}</div>}
      </div>
    </div>
  );
}
