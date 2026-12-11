import { useCallback, useEffect, useMemo, useState } from "react";
import { api, errText, type InboxItem } from "../api";
import { useStore } from "../store";
import { navigate } from "../router";
import { Modal, StateView } from "./bits";
import { Icon } from "./Icon";

/** Intenta asociar con Steam los juegos locales nuevos. Nada se asocia sin confianza alta; sin catálogo o sin red no hace nada. */
function useAutoMatch() {
  const { t, toast, reload } = useStore();
  return useCallback(() => {
    void api.steamAutoMatch().then(async (r) => {
      if (r.matched > 0) {
        await reload();
        toast(t("steam.auto", { n: r.matched }));
      }
    }).catch(() => undefined);
  }, [t, toast, reload]);
}

/** Añadir un juego a mano: se elige el .exe y se corrige el título. */
export function AddGameDialog() {
  const autoMatch = useAutoMatch();
  const { t, setDialog, run, toast, demo } = useStore();
  const [exe, setExe] = useState("");
  const [title, setTitle] = useState("");
  const [busy, setBusy] = useState(false);
  const close = useCallback(() => setDialog(null), [setDialog]);

  const pick = async () => {
    if (demo) {
      toast(t("demo.action"));
      return;
    }
    try {
      const p = await api.pickExe();
      if (!p) return;
      setExe(p);
      setTitle(await api.suggestTitle(p));
    } catch (e) {
      toast(errText(e));
    }
  };

  const add = async () => {
    setBusy(true);
    const id = await run(() => api.addLocal(title, exe));
    setBusy(false);
    if (id) {
      autoMatch();
      toast(t("add.done", { name: title.trim() }));
      close();
      navigate(`/game/${encodeURIComponent(id)}`);
    }
  };

  return (
    <Modal
      title={t("add.title")}
      onClose={close}
      footer={
        <>
          <button className="btn" onClick={close}>{t("edit.reset")}</button>
          <button className="btn primary" disabled={!exe || !title.trim() || busy} onClick={() => void add()}>{t("add.confirm")}</button>
        </>
      }
    >
      <p className="muted">{t("add.hint")}</p>
      <div className="edit">
        <label>
          {t("add.exe")}
          <span className="manual-add">
            <input value={exe} readOnly placeholder="C:\…\juego.exe" style={{ flex: 1 }} />
            <button className="btn" onClick={() => void pick()}>{t("add.pick")}</button>
          </span>
        </label>
        <label>
          {t("add.name")}
          <input value={title} onChange={(e) => setTitle(e.target.value)} />
        </label>
      </div>
    </Modal>
  );
}

interface Row extends InboxItem {
  checked: boolean;
  title: string;
}

/** Bandeja de revisión del escáner. */
export function ScanDialog() {
  const autoMatch = useAutoMatch();
  const { t, setDialog, run, toast, demo, prefs } = useStore();
  const [rows, setRows] = useState<Row[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [others, setOthers] = useState(false);
  const close = useCallback(() => setDialog(null), [setDialog]);

  const load = useCallback(async () => {
    const list = await api.inboxList();
    setRows(list.map((i) => ({ ...i, checked: i.likely, title: i.name })));
  }, []);

  const scan = useCallback(async () => {
    setScanning(true);
    try {
      const n = await api.scanRun();
      await load();
      if (n > 0) toast(t("scan.found", { n }));
    } catch (e) {
      toast(errText(e));
      setRows([]);
    }
    setScanning(false);
  }, [load, toast, t]);

  useEffect(() => {
    if (demo) {
      setRows([]);
      return;
    }
    void scan();
  }, [demo, scan]);

  const shown = useMemo(() => (rows ?? []).filter((r) => others || r.likely), [rows, others]);
  const hiddenCount = (rows ?? []).filter((r) => !r.likely).length;
  const selected = shown.filter((r) => r.checked);
  const patch = (id: number, p: Partial<Row>) => setRows((all) => (all ?? []).map((r) => (r.id === id ? { ...r, ...p } : r)));

  const importSel = async () => {
    const ids = await run(() => api.inboxImport(selected.map((r) => ({ id: r.id, title: r.title }))));
    if (ids) {
      autoMatch();
      toast(t("scan.imported", { n: ids.length }));
      await load();
    }
  };
  const dismissSel = async () => {
    await api.inboxDismiss(selected.map((r) => r.id)).catch((e) => toast(errText(e)));
    await load();
  };

  return (
    <Modal
      wide
      title={t("scan.title")}
      onClose={close}
      footer={
        <>
          <button className="btn" onClick={() => void scan()} disabled={scanning}>{t("scan.again")}</button>
          <span className="spacer" />
          <button className="btn" disabled={selected.length === 0} onClick={() => void dismissSel()}>{t("scan.dismiss")}</button>
          <button className="btn primary" disabled={selected.length === 0} onClick={() => void importSel()}>{t("scan.import", { n: selected.length })}</button>
        </>
      }
    >
      <p className="note">{t("scan.note")}</p>
      {scanning || rows === null ? (
        <StateView kind="loading" title={t("scan.running")} />
      ) : shown.length === 0 && hiddenCount === 0 ? (
        <StateView kind="empty" title={t("scan.empty")} />
      ) : (
        <>
          {shown.map((r) => (
            <div key={r.id} className="review-row" style={{ gridTemplateColumns: "24px 1fr auto" }}>
              <input type="checkbox" checked={r.checked} aria-label={r.title} onChange={(e) => patch(r.id, { checked: e.target.checked })} />
              <div style={{ minWidth: 0 }}>
                <input value={r.title} aria-label={t("add.name")} onChange={(e) => patch(r.id, { title: e.target.value })} style={{ width: "100%" }} />
                <div className="muted small" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={r.exePath}>{r.exePath}</div>
              </div>
              <div className="tags">
                <span className="tag soft">{t(`scan.origin.${r.origin}` as "scan.origin.downloads")}</span>
                <span className="tag soft">{(r.size / 1e6).toLocaleString(prefs.lang === "es" ? "es-ES" : "en-US", { maximumFractionDigits: 0 })} MB</span>
              </div>
            </div>
          ))}
          {hiddenCount > 0 && !others && (
            <button className="btn link" onClick={() => setOthers(true)}><Icon name="plus" size={14} /> {t("scan.others", { n: hiddenCount })}</button>
          )}
        </>
      )}
    </Modal>
  );
}
