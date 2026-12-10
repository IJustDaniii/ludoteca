import { useEffect, useState } from "react";

export type GameTab = "resumen" | "logros" | "sesiones" | "editar";
export const GAME_TABS: GameTab[] = ["resumen", "logros", "sesiones", "editar"];

export type Route =
  | { name: "home" }
  | { name: "library" }
  | { name: "recent" }
  | { name: "favorites" }
  | { name: "collections"; id?: string }
  | { name: "achievements" }
  | { name: "stats" }
  | { name: "settings" }
  | { name: "game"; id: string; tab: GameTab };

export function parseHash(hash: string): Route {
  const parts = hash.replace(/^#\/?/, "").split("/").filter(Boolean).map(decodeURIComponent);
  switch (parts[0]) {
    case "library": return { name: "library" };
    case "recent": return { name: "recent" };
    case "favorites": return { name: "favorites" };
    case "collections": return { name: "collections", id: parts[1] };
    case "achievements": return { name: "achievements" };
    case "stats": return { name: "stats" };
    case "settings": return { name: "settings" };
    case "game":
      if (parts[1]) {
        const tab = GAME_TABS.includes(parts[2] as GameTab) ? (parts[2] as GameTab) : "resumen";
        return { name: "game", id: parts[1], tab };
      }
      return { name: "library" };
    default: return { name: "home" };
  }
}

export function gameHref(id: string, tab?: GameTab): string {
  return `#/game/${encodeURIComponent(id)}${tab && tab !== "resumen" ? `/${tab}` : ""}`;
}

export function navigate(path: string): void {
  window.location.hash = path;
}

export function useRoute(): Route {
  const [route, setRoute] = useState<Route>(() => parseHash(window.location.hash));
  useEffect(() => {
    const on = () => setRoute(parseHash(window.location.hash));
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, []);
  return route;
}
