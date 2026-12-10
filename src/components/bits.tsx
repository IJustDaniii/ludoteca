import type { ReactNode } from "react";
import type { Game, Platform } from "../types";
import { useStore } from "../store";
import { Icon } from "./Icon";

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
  // Hasta el hito 7 no hay portadas reales: se genera una por juego.
  const h = game.hue;
  return (
    <div
      className={`cover${big ? " cover-big" : ""}`}
      style={{ background: `linear-gradient(160deg, hsl(${h} 55% 40%), hsl(${(h + 50) % 360} 60% 16%))` }}
    >
      <span className="cover-title">{game.title}</span>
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
