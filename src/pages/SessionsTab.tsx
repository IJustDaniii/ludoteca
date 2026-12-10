import { useMemo } from "react";
import type { Game } from "../types";
import { useStore } from "../store";
import { formatDate, formatPlaytime } from "../lib/format";
import { Icon } from "../components/Icon";
import { StateView } from "../components/bits";

const DAY = 86_400_000;

export function SessionsTab({ game }: { game: Game }) {
  const { t, prefs, updateGame } = useStore();
  const sessions = game.sessions;
  const sum = sessions.reduce((s, x) => s + x.minutes, 0);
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
    updateGame(game.id, (g) => ({
      ...g,
      minutes: g.minutes - g.sessions[index].minutes + safe,
      sessions: g.sessions.map((s, i) => (i === index ? { ...s, minutes: safe } : s)),
    }));
  };
  const remove = (index: number) =>
    updateGame(game.id, (g) => ({ ...g, minutes: g.minutes - g.sessions[index].minutes, sessions: g.sessions.filter((_, i) => i !== index) }));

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

      <label className="inline initial">
        {t("sessions.initial")}
        <input
          type="number"
          min={0}
          value={initial}
          onChange={(e) => updateGame(game.id, { minutes: sum + Math.max(0, Number(e.target.value) || 0) })}
        />
      </label>
      <p className="muted small">{t("sessions.initial.help")}</p>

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
                  <input
                    className="num-input"
                    type="number"
                    min={1}
                    value={s.minutes}
                    aria-label={t("sessions.minutes")}
                    onChange={(e) => setMinutes(i, Number(e.target.value))}
                  />{" "}
                  <span className="muted">{t("sessions.minutes")}</span>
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
