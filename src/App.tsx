import { StoreProvider, useStore } from "./store";
import { useRoute } from "./router";
import { UpdaterContext, useUpdaterState } from "./useUpdater";
import { installUpdate } from "./updater";
import { Sidebar, TopBar } from "./components/Shell";
import { Toasts } from "./components/bits";
import { Home } from "./pages/Home";
import { GamePage } from "./pages/Game";
import { AchievementsPage, Collections, Favorites, Library, Recent } from "./pages/Lists";
import { Stats } from "./pages/Stats";
import { Settings } from "./pages/Settings";

function Shell() {
  const route = useRoute();
  const { t } = useStore();
  const upd = useUpdaterState();

  return (
    <UpdaterContext.Provider value={upd}>
      <div className="shell">
        <Sidebar route={route} />
        <div className="main">
          <TopBar route={route} />
          {upd.info?.ready && (
            <div className="banner-update" role="status">
              <strong>{t("settings.updates.ready")}</strong>
              <span>{t("settings.updates.readytext", { v: upd.info.version })}</span>
              <button className="btn primary" onClick={() => void installUpdate(true)}>{t("settings.updates.restart")}</button>
            </div>
          )}
          <main className="content" id="content">
            {route.name === "home" && <Home />}
            {route.name === "library" && <Library />}
            {route.name === "recent" && <Recent />}
            {route.name === "favorites" && <Favorites />}
            {route.name === "collections" && <Collections id={route.id} />}
            {route.name === "achievements" && <AchievementsPage />}
            {route.name === "stats" && <Stats />}
            {route.name === "settings" && <Settings />}
            {route.name === "game" && <GamePage id={route.id} tab={route.tab} />}
          </main>
        </div>
        <Toasts />
      </div>
    </UpdaterContext.Provider>
  );
}

export function App() {
  return (
    <StoreProvider>
      <Shell />
    </StoreProvider>
  );
}
