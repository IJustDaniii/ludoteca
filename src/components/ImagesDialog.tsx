import { useState } from "react";
import { api } from "../api";
import { useStore } from "../store";
import { useRemoteImage } from "../lib/remoteImage";
import type { Game } from "../types";
import { Modal } from "./bits";
import { ImagePickerDialog } from "./MediaDialogs";

const KINDS = ["cover", "banner", "logo"] as const;
type Kind = (typeof KINDS)[number];

function Slot({ game, kind, onSearch }: { game: Game; kind: Kind; onSearch: () => void }) {
  const { t, run, toast, demo } = useStore();
  const remote = useRemoteImage(game.id, kind, !game[kind] && game.remote && !demo);
  const src = game[kind] ?? remote;
  const local = (clear: boolean) => {
    if (demo) return toast(t("demo.action"));
    void run(async () => {
      if (clear) await api.clearImage(game.id, kind);
      else await api.setImage(game.id, kind);
    });
  };
  return (
    <section className={`imgslot k-${kind}`}>
      <h3>{t(`edit.drop.${kind}`)}</h3>
      <div className="imgslot-view">{src ? <img src={src} alt="" /> : <span className="muted">{t(kind === "banner" && (game.cover || game.remote) ? "images.made" : "images.none")}</span>}</div>
      <div className="imgslot-actions">
        <button className="btn primary" onClick={() => local(false)}>{t("images.mine")}</button>
        <button className="btn" onClick={() => (demo ? toast(t("demo.action")) : onSearch())}>{t("images.web")}</button>
        {game[kind] && <button className="btn link" onClick={() => local(true)}>{t("edit.image.clear")}</button>}
      </div>
    </section>
  );
}

/** Portada, banner y logo de un juego: la imagen que quieras, de tu PC o de internet. */
export function ImagesDialog({ game, onClose }: { game: Game; onClose: () => void }) {
  const { t } = useStore();
  const [picking, setPicking] = useState<Kind | null>(null);
  // Un diálogo cada vez: así Esc vuelve a este panel en vez de cerrarlo todo.
  if (picking) return <ImagePickerDialog game={game} kind={picking} onClose={() => setPicking(null)} />;
  return (
    <Modal wide title={t("images.title", { name: game.title })} onClose={onClose}>
      <div className="imgslots">
        {KINDS.map((k) => (
          <Slot key={k} game={game} kind={k} onSearch={() => setPicking(k)} />
        ))}
      </div>
      <p className="muted small">{t("edit.image.note")}</p>
    </Modal>
  );
}
