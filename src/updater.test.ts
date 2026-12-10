import { beforeEach, describe, expect, it } from "vitest";
import { CHECK_INTERVAL_MS, getAutoUpdate, setAutoUpdate } from "./updater";

const store = new Map<string, string>();
beforeEach(() => {
  store.clear();
  (globalThis as unknown as { localStorage: Storage }).localStorage = {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v),
  } as Storage;
});

describe("updater", () => {
  it("comprueba cada 12 horas", () => {
    expect(CHECK_INTERVAL_MS).toBe(43_200_000);
  });
  it("la actualización automática está activa por defecto", () => {
    expect(getAutoUpdate()).toBe(true);
  });
  it("recuerda que se desactive", () => {
    setAutoUpdate(false);
    expect(getAutoUpdate()).toBe(false);
  });
});
