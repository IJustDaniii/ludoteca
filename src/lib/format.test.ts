import { describe, expect, it } from "vitest";
import { formatPlaytime, formatRelative, formatPercent } from "./format";

describe("formatPlaytime", () => {
  it("minutos, horas y sin jugar", () => {
    expect(formatPlaytime(0)).toBe("Sin jugar");
    expect(formatPlaytime(45)).toBe("45 min");
    expect(formatPlaytime(90)).toBe("1,5 h");
    expect(formatPlaytime(3150)).toBe("53 h");
  });
  it("en inglés", () => {
    expect(formatPlaytime(0, "en")).toBe("Not played");
    expect(formatPlaytime(90, "en")).toBe("1.5 h");
  });
});

describe("formatRelative", () => {
  const now = Date.parse("2026-12-10T12:00:00Z");
  it("ayer y hace días", () => {
    expect(formatRelative("2026-12-09T12:00:00Z", "es", now)).toBe("ayer");
    expect(formatRelative("2026-12-05T12:00:00Z", "es", now)).toBe("hace 5 días");
  });
  it("horas y meses", () => {
    expect(formatRelative("2026-12-10T09:00:00Z", "es", now)).toBe("hace 3 horas");
    expect(formatRelative("2026-09-10T12:00:00Z", "es", now)).toBe("hace 3 meses");
  });
});

describe("formatPercent", () => {
  it("usa coma decimal en español", () => {
    expect(formatPercent(12.4)).toBe("12,4 %");
  });
});
