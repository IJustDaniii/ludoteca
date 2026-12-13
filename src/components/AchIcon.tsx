import type { Achievement } from "../types";
import { Icon } from "./Icon";

/** Icono de un logro, con el resplandor de los raros y el gris de los pendientes. */
export function AchIcon({ a, hue }: { a: Achievement; hue: number }) {
  const secret = a.hidden && !a.unlockedAt;
  const rare = !!a.unlockedAt && a.rarity !== null && a.rarity < 10;
  // Pendiente: Steam publica un icono gris propio; si no lo hay, se apaga el de color.
  const gray = !a.unlockedAt ? a.iconGray : null;
  const src = secret ? null : gray || a.icon;
  return (
    <span className={`ach-ico${rare ? " rare-glow" : ""}${a.unlockedAt ? "" : gray ? " pending" : " locked"}${secret ? " secret" : ""}`} style={{ background: src || secret ? undefined : `hsl(${(hue + a.id.length * 17) % 360} 45% 32%)` }}>
      {src ? <img src={src} alt="" loading="lazy" /> : <Icon name={secret ? "lock" : "trophy"} size={20} />}
    </span>
  );
}
