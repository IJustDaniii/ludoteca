// Capa de acceso a datos. En la app de escritorio habla con el backend Rust (SQLite);
// en el navegador (desarrollo) o con ?games=N usa datos de ejemplo en memoria.
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Achievement, Game, Session } from "./types";

export const inTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Modo demo: solo en desarrollo (navegador) o al pedirlo con ?games=N. */
export function demoCount(): number | null {
  if (typeof window === "undefined") return null;
  const raw = new URLSearchParams(window.location.search).get("games");
  if (raw !== null) {
    const n = Number(raw);
    return Number.isFinite(n) && n > 0 ? Math.min(n, 5000) : 32;
  }
  return inTauri() ? null : 32;
}
export const isDemo = (): boolean => demoCount() !== null;

export interface AppInfo {
  dataDir: string;
  imagesDir: string;
  version: string;
}

export interface Detail {
  achievements: Achievement[];
  sessions: Session[];
}

export interface InboxItem {
  id: number;
  name: string;
  exePath: string;
  folder: string;
  origin: string;
  size: number;
  likely: boolean;
}

export interface SteamStatus {
  hasKey: boolean;
  steamId: string | null;
  applistSize: number;
  applistAt: string | null;
  syncedAt: string | null;
}

export interface EpicStatus {
  enabled: boolean;
  installed: boolean;
  loggedIn: boolean;
  version: string;
  syncedAt: string | null;
}

export interface ImageOptions {
  store: string[];
  grid: { url: string; thumb: string; width: number; height: number; author: string }[];
  gridName: string | null;
  current: string | null;
}

export interface IgdbSuggestion {
  id: number;
  name: string;
  summary: string;
  year: number;
  developer: string;
  publisher: string;
  genres: string[];
  cover: string | null;
}

export interface SyncAll {
  steam: { added: number; updated: number; total: number } | null;
  epic: { added: number; updated: number; total: number } | null;
  errors: string[];
  skipped: boolean;
}

export interface NetEntry {
  ts: string;
  host: string;
  kind: string;
  status: number;
  bytes: number;
}

export interface Activity {
  weeks: { key: string; minutes: number }[];
  months: { key: string; minutes: number }[];
  rarest: { gameId: string; gameTitle: string; name: string; rarity: number }[];
}

export interface NewsEvent {
  gid: string;
  title: string;
  summary: string;
  kind: "broadcast" | "patch" | "update" | "news";
  /** Segundos Unix. */
  date: number;
  image: string | null;
  comments: number;
  likes: number;
  url: string;
}

export interface Person {
  id: string;
  name: string;
  avatar: string;
  state: "ingame" | "online" | "away" | "offline";
  url: string;
}

export interface Friends {
  recent: (Person & { minutes: number })[];
  before: (Person & { minutes: number })[];
}

export interface Dlc {
  appid: number;
  name: string;
  by: string;
  image: string;
  url: string;
}

export interface LocalSteam {
  queued: number[];
  cloud: number[];
  downloaded: number;
}

export interface SteamCandidate {
  appid: number;
  name: string;
  score: number;
  cover: string;
}

type Raw =Omit<Game, "achievements" | "sessions">;

export function errText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

export const api = {
  info: () => invoke<AppInfo>("app_info"),
  async library(imagesDir: string): Promise<Game[]> {
    const raw = await invoke<Raw[]>("library");
    const url = (n: string | null) => (n ? convertFileSrc(`${imagesDir}\\${n}`) : null);
    return raw.map((g) => ({ ...g, cover: url(g.cover), banner: url(g.banner), logo: url(g.logo), achievements: [], sessions: [] }));
  },
  detail: (id: string) => invoke<Detail>("game_detail", { id }),
  addLocal: (title: string, exePath: string) => invoke<string>("add_local_game", { title, exePath }),
  deleteGame: (id: string) => invoke<void>("delete_game", { id }),
  saveEdit: (id: string, patch: Record<string, unknown>) => invoke<void>("save_edit", { id, patch }),
  pickExe: () => invoke<string | null>("pick_exe"),
  suggestTitle: (exePath: string) => invoke<string>("suggest_title", { exePath }),
  setImage: (id: string, kind: "cover" | "banner" | "logo") => invoke<string | null>("set_game_image", { id, kind }),
  clearImage: (id: string, kind: "cover" | "banner" | "logo") => invoke<void>("clear_game_image", { id, kind }),
  running: () => invoke<string[]>("running_games"),
  launch: (id: string) => invoke<void>("launch_game", { id }),
  addSession: (id: string, start: string, minutes: number) => invoke<void>("add_session", { id, start, minutes }),
  deleteSession: (id: string, start: string) => invoke<void>("delete_session", { id, start }),
  setBaseMinutes: (id: string, minutes: number) => invoke<void>("set_base_minutes", { id, minutes }),
  achAdd: (id: string, name: string, description: string) => invoke<string>("ach_add", { id, name, description }),
  achSet: (id: string, achId: string, unlocked: boolean) => invoke<void>("ach_set", { id, achId, unlocked }),
  achDelete: (id: string, achId: string) => invoke<void>("ach_delete", { id, achId }),
  duplicates: () => invoke<string[][]>("duplicates"),
  mergeGames: (keep: string, drop: string) => invoke<void>("merge_games", { keep, drop }),
  scanRun: () => invoke<number>("scan_run"),
  inboxList: () => invoke<InboxItem[]>("inbox_list"),
  inboxImport: (items: { id: number; title: string }[]) => invoke<string[]>("inbox_import", { items }),
  inboxDismiss: (ids: number[]) => invoke<void>("inbox_dismiss", { ids }),
  getSettings: () => invoke<Record<string, string>>("get_settings"),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  exportBackup: () => invoke<string | null>("export_backup"),
  importBackup: () => invoke<string | null>("import_backup"),
  gameEvents: (id: string) => invoke<NewsEvent[]>("game_events", { id }),
  gameFriends: (id: string) => invoke<Friends | null>("game_friends", { id }),
  friendCounts: () => invoke<Record<string, number>>("friend_counts"),
  gameDlc: (id: string) => invoke<Dlc[]>("game_dlc", { id }),
  steamProfile: () => invoke<Person | null>("steam_profile"),
  steamLocal: () => invoke<LocalSteam>("steam_local"),
  openLink: (url: string) => invoke<void>("open_link", { url }),
  steamStatus: () => invoke<SteamStatus>("steam_status"),
  steamSetKey: (key: string) => invoke<void>("steam_set_key", { key }),
  steamClearKey: () => invoke<void>("steam_clear_key"),
  steamLogin: () => invoke<string>("steam_login"),
  steamLogout: () => invoke<void>("steam_logout"),
  steamSync: () => invoke<{ added: number; updated: number; total: number }>("steam_sync"),
  steamRefresh: (id: string, force = false) => invoke<{ details: boolean; achievements: boolean; requests: number }>("steam_refresh_game", { id, force }),
  steamApplistSync: () => invoke<number>("steam_applist_sync"),
  steamCandidates: (query: string) => invoke<SteamCandidate[]>("steam_candidates", { query }),
  steamAssociate: (id: string, appid: number | null) => invoke<void>("steam_associate", { id, appid }),
  steamAutoMatch: () => invoke<{ matched: number; unresolved: number }>("steam_auto_match"),
  steamImageOptions: (id: string) => invoke<Record<string, string[]> | null>("steam_image_options", { id }),
  steamScreenshots: (id: string) => invoke<string[]>("steam_screenshots", { id }),
  installGame: (id: string) => invoke<void>("install_game", { id }),
  epicStatus: () => invoke<EpicStatus>("epic_status"),
  epicSetEnabled: (enabled: boolean) => invoke<void>("epic_set_enabled", { enabled }),
  epicInstall: () => invoke<void>("epic_install"),
  epicOpenLogin: () => invoke<void>("epic_open_login"),
  epicLogin: (pasted: string) => invoke<void>("epic_login", { pasted }),
  epicLogout: () => invoke<void>("epic_logout"),
  epicSync: () => invoke<{ added: number; updated: number; total: number }>("epic_sync"),
  epicRefresh: (id: string, force = false) => invoke<boolean>("epic_refresh_game", { id, force }),
  imageGet: (id: string, kind: "cover" | "banner" | "logo" | "icon") => invoke<string | null>("image_get", { id, kind }),
  imagesPrefetch: () => invoke<{ done: number; total: number; failed: number }>("images_prefetch"),
  cacheStats: () => invoke<{ files: number; bytes: number; budgetMb: number }>("image_cache_stats"),
  cacheClear: () => invoke<void>("image_cache_clear"),
  cacheBudget: (mb: number) => invoke<void>("image_cache_budget", { mb }),
  mediaStatus: () => invoke<{ sgdb: boolean; igdb: boolean }>("media_status"),
  sgdbSetKey: (key: string) => invoke<void>("sgdb_set_key", { key }),
  sgdbClearKey: () => invoke<void>("sgdb_clear_key"),
  igdbSet: (clientId: string, secret: string) => invoke<void>("igdb_set", { clientId, secret }),
  igdbClear: () => invoke<void>("igdb_clear"),
  imageOptions: (id: string, kind: "cover" | "banner" | "logo") => invoke<ImageOptions>("image_options", { id, kind }),
  imageChoose: (id: string, kind: "cover" | "banner" | "logo", url: string) => invoke<void>("image_choose", { id, kind, url }),
  imageUnchoose: (id: string, kind: "cover" | "banner" | "logo") => invoke<void>("image_unchoose", { id, kind }),
  igdbSearch: (query: string) => invoke<IgdbSuggestion[]>("igdb_search", { query }),
  syncAll: (force: boolean) => invoke<SyncAll>("sync_all", { force }),
  netLog: (limit = 50) => invoke<NetEntry[]>("net_log", { limit }),
  statsActivity: () => invoke<Activity>("stats_activity"),
  collectionRename: (old: string, next: string) => invoke<void>("collection_rename", { old, new: next }),
  collectionDelete: (name: string) => invoke<void>("collection_delete", { name }),
  onSyncProgress: (fn: (p: { task: string; done: number; total: number }) => void) => listen<{ task: string; done: number; total: number }>("sync-progress", (e) => fn(e.payload)),
  onGameState: (fn: (p: { id: string; running: boolean; minutes: number }) => void) => listen<{ id: string; running: boolean; minutes: number }>("game-state", (e) => fn(e.payload)),
};
