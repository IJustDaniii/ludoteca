import { useEffect, useState } from "react";
import { api, errText } from "../api";
import { useStore } from "../store";
import { Modal } from "./bits";
import { PlatformBadge } from "./bits";

/** Juegos con el mismo nombre en varias tiendas: se pueden unir en uno (horas, logros y colecciones se conservan). */
export function DuplicatesDialog({ onClose }: { onClose: () => void }) {
  const { t, games, toast, reload } = useStore();
  const [groups, setGroups] = useState<string[][] | null>(null);
  const [busy, setBusy] = useState(false);

  const load = () => api.duplicates().then(setGroups).catch((e) => toast(errText(e)));
  useEffect(() => {
    void load();
  }, []);

  const merge = async (ids: string[]) => {
    // Se conserva el que tiene más fuentes y más horas; los demás se unen en él.
    const list = ids.map((id) => games.find((g) => g.id === id)).filter((g) => g !== undefined);
    list.sort((a, b) => b.platforms.length - a.platforms.length || b.minutes - a.minutes);
    const [keep, ...rest] = list;
    if (!keep) return;
    setBusy(true);
    try {
      for (const d of rest) await api.mergeGames(keep.id, d.id);
      await reload();
      toast(t("dups.merged"));
      await load();
    } catch (e) {
      toast(errText(e));
    }
    setBusy(false);
  };

  return (
    <Modal title={t("dups.title")} onClose={onClose} wide>
      <p className="muted small">{t("dups.help")}</p>
      {groups && groups.length === 0 && <p>{t("dups.none")}</p>}
      {(groups ?? []).map((ids) => (
        <div key={ids.join()} className="meta-pick">
          {ids.map((id) => {
            const g = games.find((x) => x.id === id);
            return g ? <span key={id}><strong>{g.title}</strong> {g.platforms.map((p) => <PlatformBadge key={p} platform={p} />)}</span> : null;
          })}
          <span><button className="btn" disabled={busy} onClick={() => void merge(ids)}>{t("dups.merge")}</button></span>
        </div>
      ))}
    </Modal>
  );
}
