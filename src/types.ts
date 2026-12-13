export type Platform = "steam" | "epic" | "local";
export type Status = "playing" | "completed" | "pending" | "dropped" | "none";
export type AchievementsSource = "steam" | "epic" | "manual" | "none";
export type Lang = "es" | "en";

export interface Achievement {
  id: string;
  name: string;
  description: string;
  /** ISO. null = pendiente. */
  unlockedAt: string | null;
  /** % global de jugadores que lo tienen. null en logros manuales. */
  rarity: number | null;
  hidden: boolean;
  icon?: string | null;
  /** Icono en gris para cuando está pendiente. */
  iconGray?: string | null;
  origin?: string;
}

export interface Session {
  /** ISO de inicio. */
  start: string;
  minutes: number;
  /** false = no suma al total (tiempo local de un juego que ya mide Steam). */
  counted?: boolean;
}

export interface Game {
  id: string;
  title: string;
  platforms: Platform[];
  installed: boolean;
  minutes: number;
  lastPlayed: string | null;
  addedAt: string;
  hue: number;
  genres: string[];
  tags: string[];
  status: Status;
  favorite: boolean;
  developer: string;
  publisher: string;
  year: number;
  description: string;
  notes: string;
  exePath: string;
  args: string;
  workDir: string;
  achievementsSource: AchievementsSource;
  /** Recuentos siempre presentes; la lista completa solo se carga al abrir la ficha. */
  achDone: number;
  achTotal: number;
  achievements: Achievement[];
  sessions: Session[];
  collections: string[];
  cover: string | null;
  /** Iconito de la barra lateral ya resuelto (si no, se pide a la caché). */
  icon?: string | null;
  banner: string | null;
  logo: string | null;
  /** Hay una imagen remota que se baja bajo demanda. */
  remote: boolean;
  steamAppid: number | null;
  steamOwned: boolean;
  epicApp: string | null;
}
