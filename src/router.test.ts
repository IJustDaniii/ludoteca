import { describe, expect, it } from "vitest";
import { gameHref, parseHash } from "./router";

describe("parseHash", () => {
  it("rutas básicas", () => {
    expect(parseHash("")).toEqual({ name: "home" });
    expect(parseHash("#/library")).toEqual({ name: "library" });
    expect(parseHash("#/stats")).toEqual({ name: "stats" });
  });
  it("ficha con pestaña", () => {
    expect(parseHash("#/game/abc")).toEqual({ name: "game", id: "abc", tab: "resumen" });
    expect(parseHash("#/game/abc/logros")).toEqual({ name: "game", id: "abc", tab: "logros" });
    expect(parseHash("#/game/abc/inventada")).toEqual({ name: "game", id: "abc", tab: "resumen" });
  });
  it("colecciones con nombre codificado", () => {
    expect(parseHash("#/collections/Para%20jugar")).toEqual({ name: "collections", id: "Para jugar" });
  });
  it("ruta desconocida vuelve a inicio", () => {
    expect(parseHash("#/nada")).toEqual({ name: "home" });
  });
  it("gameHref es reversible", () => {
    expect(parseHash(gameHref("a b", "sesiones"))).toEqual({ name: "game", id: "a b", tab: "sesiones" });
  });
});
