import { useTranslation } from "react-i18next";

import type { MainAppTab } from "../shell/MainAppShell";

export function HomeScreen({ onOpen }: { onOpen: (tab: MainAppTab) => void }) {
  const { t } = useTranslation();

  const cards: { tab: MainAppTab; icon: string; title: string; body: string }[] = [
    { tab: "chat", icon: "chat_bubble", title: t("home.cardChatTitle"), body: t("home.cardChatBody") },
    { tab: "security", icon: "shield", title: t("home.cardSecurityTitle"), body: t("home.cardSecurityBody") },
    { tab: "data", icon: "cloud_sync", title: t("home.cardDataTitle"), body: t("home.cardDataBody") },
  ];

  return (
    <div className="exo-page">
      <div className="exo-page-inner">
        <header className="exo-page-hero">
          <h1 className="exo-page-title">{t("home.title")}</h1>
          <p className="exo-page-subtitle">{t("home.subtitle")}</p>
        </header>

        <div className="home-card-grid">
          {cards.map((c) => (
            <button key={c.tab} type="button" className="home-card" onClick={() => onOpen(c.tab)}>
              <span className="material-symbols-outlined home-card-icon" aria-hidden>
                {c.icon}
              </span>
              <span className="home-card-title">{c.title}</span>
              <span className="home-card-body">{c.body}</span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
