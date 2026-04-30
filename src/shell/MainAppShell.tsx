import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

export type MainAppTab = "home" | "security" | "data" | "chat";

export type MainAppShellProps = {
  activeTab: MainAppTab;
  appLanguage: string;
  onAppLanguageChange: (lng: string) => void;
  onNavigate: (tab: MainAppTab) => void;
  onLock: () => void;
  children: ReactNode;
};

export function MainAppShell({
  activeTab,
  appLanguage,
  onAppLanguageChange,
  onNavigate,
  onLock,
  children,
}: MainAppShellProps) {
  const { t } = useTranslation();

  return (
    <div className="main-app-shell">
      <aside className="stitch-sidebar">
        <div className="stitch-brand">
          <div className="stitch-brand-logo" aria-hidden>
            <span className="material-symbols-outlined">forum</span>
          </div>
          <div>
            <div className="stitch-brand-name">ExoTikA</div>
            <div className="stitch-brand-tag">{t("chat.brandTagline")}</div>
          </div>
        </div>

        <button type="button" className="stitch-btn-new-thread" onClick={() => onNavigate("chat")}>
          <span className="material-symbols-outlined">chat_bubble</span>
          {t("home.openChat")}
        </button>

        <nav className="stitch-nav" aria-label="App">
          <button
            type="button"
            className={activeTab === "home" ? "stitch-nav-item active" : "stitch-nav-item"}
            onClick={() => onNavigate("home")}
          >
            <span className="material-symbols-outlined">home</span>
            {t("common.home")}
          </button>
          <button
            type="button"
            className={activeTab === "security" ? "stitch-nav-item active" : "stitch-nav-item"}
            onClick={() => onNavigate("security")}
          >
            <span className="material-symbols-outlined">shield</span>
            {t("auth.securityTitle")}
          </button>
          <button
            type="button"
            className={activeTab === "data" ? "stitch-nav-item active" : "stitch-nav-item"}
            onClick={() => onNavigate("data")}
          >
            <span className="material-symbols-outlined">cloud_sync</span>
            {t("common.data")}
          </button>
        </nav>

        <div className="stitch-sidebar-spacer" />

        <div className="stitch-sidebar-footer">
          <select className="lang-select" aria-label="Language" value={appLanguage} onChange={(e) => onAppLanguageChange(e.target.value)}>
            <option value="ru">{t("lang.ru")}</option>
            <option value="en">{t("lang.en")}</option>
          </select>
          <button type="button" className="stitch-lock-btn" onClick={onLock}>
            <span className="material-symbols-outlined" style={{ fontSize: "18px" }}>
              lock
            </span>
            {t("common.lockNow")}
          </button>
        </div>
      </aside>

      <div className="main-app-shell-content">{children}</div>
    </div>
  );
}
