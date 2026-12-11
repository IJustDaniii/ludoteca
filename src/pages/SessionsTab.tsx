import { useMemo, useState } from "react";
import { api } from "../api";
import type { Game } from "../types";
import { useStore } from "../store";
import { formatDate, formatPlaytime } from "../lib/format";
import { Icon } from "../components/Icon";
import { StateView } from "../components/bits";

const DAY = 86_400_000;

export function SessionsTab({ game }: { game: Game }) {
  const { t, prefs, updateGame, demo, run } = useStore();
  const sessions = game.sessions;
  const sum = sessions.filter((x) => x.counted !== false).reduce((s, x) => s + x.minutes, 0);
  const [day, setDay] = useState(() => new Date().toISOString().slice(0, 10));
  const [mins, setMins] = useState(30);
  const editableBase = demo || (game.platforms.includes("local") && !game.steamOwned);
  const initial = Math.max(0, game.minutes - sum);

  const days = useMemo(() => {
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    return Array.from({ length: 14 }, (_, i) => {
      const d = new Date(today.getTime() - (13 - i) * DAY);
      const minutes = sessions
        .filter((s) => new Date(s.start).setHours(0, 0, 0, 0) === d.getTime())
        .reduce((a, s) => a + s.minutes, 0);
      return { d, minutes };
    });
  }, [sessions]);
  const max = Math.max(60, ...days.map((x) => x.minutes));

  const setMinutes = (index: number, minutes: number) => {
    const safe = Math.max(1, Math.round(minutes) || 1);
    void updateGame(game.id, (g) => ({
      ...g,
      minutes: g.minutes - g.sessions[index].minutes + safe,
      sessions: g.sessions.map((s, i) => (i === index ? { ...s, minutes: safe } : s)),
    }));
  };
  const remove = (index: number) => {
    const s = sessions[index];
    if (demo) {
      void updateGame(game.id, (g) => ({ ...g, minutes: g.minutes - s.minutes, sessions: g.sessions.filter((_, i) => i !== index) }));
    } else {
      void run(() => api.deleteSession(game.id, s.start), true);
    }
  };
  const addSession = () => {
    const start = new Date(`${day}T12:00:00`).toISOString();
    if (demo) {
      void updateGame(game.id, (g) => ({ ...g, minutes: g.minutes + mins, sessions: [{ start, minutes: mins }, ...g.sessions] }));
    } else {
      void run(() => api.addSession(game.id, start, mins), true);
    }
  };
  const setBase = (v: number) => {
    const base = Math.max(0, v || 0);
    if (demo) void updateGame(game.id, { minutes: sum + base });
    else void run(() => api.setBaseMinutes(game.id, base), true);
  };

  return (
    <div className="sessions">
      <div className="cards3">
        <div className="mini"><span className="muted">{t("sessions.total")}</span><strong>{sessions.length}</strong></div>
        <div className="mini"><span className="muted">{t("sessions.average")}</span><strong>{sessions.length ? formatPlaytime(sum / sessions.length, prefs.lang) : "—"}</strong></div>
        <div className="mini"><span className="muted">{t("sessions.longest")}</span><strong>{sessions.length ? formatPlaytime(Math.max(...sessions.map((s) => s.minutes)), prefs.lang) : "—"}</strong></div>
      </div>

      <h2>{t("sessions.chart")}</h2>
      <div className="bars" role="img" aria-label={t("sessions.chart")}>
        {days.map(({ d, minutes }) => (
          <div key={d.getTime()} className="bar-col" title={`${formatDate(d.toISOString(), prefs.lang)}: ${formatPlaytime(minutes, prefs.lang)}`}>
            <div className="bar" style={{ height: `${(minutes / max) * 100}%` }} />
            <span className="muted small">{d.getDate()}</span>
          </div>
        ))}
      </div>

      {editableBase && (
        <>
          <label className="inline initial">
            {t("sessions.initial")}
            <input type="number" min={0} defaultValue={initial} key={initial} onBlur={(e) => { if (Number(e.target.value) !== initial) setBase(Number(e.target.value)); }} />
          </label>
          <p className="muted small">{t("sessions.initial.help")}</p>
        </>
      )}

      <form className="manual-add" onSubmit={(e) => { e.preventDefault(); addSession(); }}>
        <label className="inline">{t("sessions.add.date")}<input type="date" value={day} onChange={(e) => setDay(e.target.value)} /></label>
        <label className="inline">{t("sessions.add.minutes")}<input className="num-input" type="number" min={1} max={1440} value={mins} onChange={(e) => setMins(Number(e.target.value))} /></label>
        <button className="btn" type="submit"><Icon name="plus" size={14} /> {t("sessions.add")}</button>
      </form>

      <h2>{t("sessions.history")}</h2>
      {sessions.length === 0 ? (
        <StateView kind="empty" title={t("sessions.empty")} text={t("sessions.empty.text")} />
      ) : (
        <table className="table">
          <tbody>
            {sessions.map((s, i) => (
              <tr key={s.start}>
                <td>{new Date(s.start).toLocaleString(prefs.lang === "es" ? "es-ES" : "en-US", { dateStyle: "medium", timeStyle: "short" })}</td>
                <td>
                  {demo ? (
                    <>
                      <input className="num-input" type="number" min={1} value={s.minutes} aria-label={t("sessions.minutes")} onChange={(e) => setMinutes(i, Number(e.target.value))} />{" "}
                      <span className="muted">{t("sessions.minutes")}</span>
                    </>
                  ) : (
                    <>{formatPlaytime(s.minutes, prefs.lang)}{s.counted === false && <span className="tag soft" style={{ marginLeft: 8 }}>{t("sessions.notcounted")}</span>}</>
                  )}
                </td>
                <td className="right">
                  <button className="icon-btn" aria-label={t("sessions.delete")} title={t("sessions.delete")} onClick={() => remove(i)}><Icon name="trash" size={16} /></button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
