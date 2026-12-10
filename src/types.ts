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
}

export interface Session {
  /** ISO de inicio. */
  start: string;
  minutes: number;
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
  achievements: Achievement[];
  sessions: Session[];
  collections: string[];
}
