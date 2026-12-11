import { useMemo, useState } from "react";
import { api } from "../api";
import type { Achievement, Game } from "../types";
import { useStore } from "../store";
import { formatDate, formatPercent } from "../lib/format";
import { Icon } from "../components/Icon";
import { StateView } from "../components/bits";

type Filter = "all" | "unlocked" | "locked";
type SortBy = "rarity" | "date" | "name";

function AchievementRow({ a, hue, manual, onToggle, onDelete }: { a: Achievement; hue: number; manual?: boolean; onToggle?: () => void; onDelete?: () => void }) {
  const { t, prefs } = useStore();
  const locked = !a.unlockedAt;
  const hiddenLocked = a.hidden && locked;
  return (
    <li className={`ach${locked ? " locked" : ""}`}>
      {manual && <input type="checkbox" className="ach-check" checked={!locked} onChange={onToggle} aria-label={a.name} />}
      {manual && !a.icon ? null : (
        <span className="ach-icon" style={{ background: `hsl(${(hue + (a.id.length * 17)) % 360} 45% 32%)` }}>
          {a.icon && !hiddenLocked ? <img src={a.icon} alt="" loading="lazy" onError={(e) => { (e.target as HTMLImageElement).style.display = "none"; }} /> : <Icon name={hiddenLocked ? "lock" : "trophy"} size={20} />}
        </span>
      )}
      <div className="ach-text">
        <strong>{hiddenLocked ? t("ach.hidden") : a.name}</strong>
        <span className="muted">{hiddenLocked ? t("ach.hidden.text") : a.description}</span>
      </div>
      <div className="ach-side">
        {a.unlockedAt && <span>{formatDate(a.unlockedAt, prefs.lang)}</span>}
        {a.rarity !== null && (
          <span className={a.rarity < 10 ? "rare" : "muted"}>
            {t("ach.rarity", { p: formatPercent(a.rarity, prefs.lang) })}
            {a.rarity < 10 && ` · ${t("ach.rare")}`}
          </span>
        )}
      </div>
      {manual && onDelete && (
        <button className="icon-btn" aria-label={t("sessions.delete")} title={t("sessions.delete")} onClick={onDelete}><Icon name="trash" size={16} /></button>
      )}
    </li>
  );
}

export function AchievementsTab({ game }: { game: Game }) {
  const { t, updateGame, demo, run } = useStore();
  const [creating, setCreating] = useState(false);
  const [filter, setFilter] = useState<Filter>("all");
  const [sortBy, setSortBy] = useState<SortBy>("rarity");
  const [draft, setDraft] = useState("");

  const { unlocked, locked } = useMemo(() => {
    const cmp = (a: Achievement, b: Achievement) => {
      if (sortBy === "name") return a.name.localeCompare(b.name, "es");
      if (sortBy === "date") return (b.unlockedAt ?? "").localeCompare(a.unlockedAt ?? "");
      return (a.rarity ?? 101) - (b.rarity ?? 101);
    };
    return {
      unlocked: game.achievements.filter((a) => a.unlockedAt).sort(cmp),
      locked: game.achievements.filter((a) => !a.unlockedAt).sort(cmp),
    };
  }, [game.achievements, sortBy]);

  const setAch = (fn: (list: Achievement[]) => Achievement[]) =>
    void updateGame(game.id, (g) => {
      const achievements = fn(g.achievements);
      return { ...g, achievements, achTotal: achievements.length, achDone: achievements.filter((x) => x.unlockedAt).length };
    });

  if (game.achievementsSource === "none" && !creating) {
    const epicOnly = game.platforms.length === 1 && game.platforms[0] === "epic";
    return (
      <StateView
        kind="empty"
        title={epicOnly ? t("ach.none.epic.title") : t("ach.none.title")}
        text={epicOnly ? t("ach.none.epic.text") : t("ach.none.text")}
        actions={<button className="btn primary" onClick={() => (demo ? void updateGame(game.id, { achievementsSource: "manual" }) : setCreating(true))}>{t("ach.none.create")}</button>}
      />
    );
  }

  // Lista de Steam de un juego que no está en la cuenta del usuario: se marca a mano, pero no se añade ni se borra.
  const steamManual = game.achievementsSource === "steam" && !game.steamOwned && !demo;
  const ownList = game.achievementsSource === "manual" || creating;
  const manual = ownList || steamManual;
  const addManual = () => {
    const name = draft.trim();
    if (!name) return;
    if (demo) setAch((l) => [...l, { id: `m${Date.now()}`, name, description: "", unlockedAt: null, rarity: null, hidden: false }]);
    else void run(() => api.achAdd(game.id, name, ""), true);
    setDraft("");
  };
  const toggle = (id: string) => {
    const cur = game.achievements.find((a) => a.id === id);
    if (demo) setAch((l) => l.map((a) => (a.id === id ? { ...a, unlockedAt: a.unlockedAt ? null : new Date().toISOString() } : a)));
    else void run(() => api.achSet(game.id, id, !cur?.unlockedAt), true);
  };
  const remove = (id: string) => {
    if (demo) setAch((l) => l.filter((a) => a.id !== id));
    else void run(() => api.achDelete(game.id, id), true);
  };

  const section = (title: string, list: Achievement[]) =>
    list.length > 0 && (
      <section>
        <h2>{title} <span className="muted">({list.length})</span></h2>
        <ul className="ach-list">
          {list.map((a) => <AchievementRow key={a.id} a={a} hue={game.hue} manual={manual} onToggle={() => toggle(a.id)} onDelete={ownList ? () => remove(a.id) : undefined} />)}
        </ul>
      </section>
    );

  return (
    <div className="ach-tab">
      <div className="toolbar">
        <div className="seg" role="group">
          {(["all", "unlocked", "locked"] as Filter[]).map((f) => (
            <button key={f} className={filter === f ? "on" : ""} aria-pressed={filter === f} onClick={() => setFilter(f)}>{t(`ach.${f}`)}</button>
          ))}
        </div>
        <span className="spacer" />
        {!ownList && (
          <label className="inline">
            {t("ach.sort")}
            <select value={sortBy} onChange={(e) => setSortBy(e.target.value as SortBy)}>
              <option value="rarity">{t("ach.sort.rarity")}</option>
              <option value="date">{t("ach.sort.date")}</option>
              <option value="name">{t("ach.sort.name")}</option>
            </select>
          </label>
        )}
      </div>
      {steamManual && <p className="warn">{t("ach.steam.manual")}</p>}
      {ownList && (
        <form className="manual-add" onSubmit={(e) => { e.preventDefault(); addManual(); }}>
          <input value={draft} placeholder={t("ach.manual.placeholder")} onChange={(e) => setDraft(e.target.value)} />
          <button className="btn" type="submit"><Icon name="plus" size={16} /> {t("ach.manual.add")}</button>
          <span className="muted small">{t("ach.manual.note")}</span>
        </form>
      )}
      {filter !== "locked" && section(t("ach.unlocked"), unlocked)}
      {filter !== "unlocked" && section(t("ach.locked"), locked)}
    </div>
  );
}
