import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { authApi } from "./auth/api";
import { ChatScreen } from "./chat/ChatScreen";
import { DataBackupPanel } from "./data/DataBackupPanel";
import { dataApi } from "./data/api";
import { RecoverPin } from "./auth/RecoverPin";
import { SecuritySettings } from "./auth/SecuritySettings";
import { SetupWizard } from "./auth/SetupWizard";
import { UnlockScreen } from "./auth/UnlockScreen";
import { HomeScreen } from "./home/HomeScreen";
import { MainAppShell } from "./shell/MainAppShell";
import "./App.css";

type Phase = "loading" | "setup" | "locked" | "main";

export default function App() {
  const { t, i18n } = useTranslation();
  const [phase, setPhase] = useState<Phase>("loading");
  const [recover, setRecover] = useState(false);
  const [mainTab, setMainTab] = useState<"home" | "security" | "data" | "chat">("chat");
  const [banner, setBanner] = useState<string | null>(null);
  const lastInput = useRef(Date.now());

  useEffect(() => {
    const bump = () => {
      lastInput.current = Date.now();
    };
    window.addEventListener("keydown", bump);
    window.addEventListener("click", bump);
    return () => {
      window.removeEventListener("keydown", bump);
      window.removeEventListener("click", bump);
    };
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        const setup = await authApi.isSetup();
        if (!setup) {
          setPhase("setup");
          return;
        }
        setPhase("locked");
      } catch {
        setPhase("setup");
      }
    })();
  }, []);

  useEffect(() => {
    if (phase !== "main") return;
    const id = window.setInterval(() => {
      const active = Date.now() - lastInput.current < 4000;
      void authApi.activityTick(active).then((st) => {
        if (st.locked) setPhase("locked");
      });
    }, 5000);
    return () => window.clearInterval(id);
  }, [phase]);

  useEffect(() => {
    if (phase !== "main") return;
    void dataApi.dbOpen().catch(() => {
      /* DB open is best-effort; errors surface when user opens Data tab */
    });
  }, [phase]);

  useEffect(() => {
    if (phase !== "main") return;
    const id = window.setInterval(() => {
      void dataApi.backupTick().catch(() => {});
    }, 60_000);
    return () => window.clearInterval(id);
  }, [phase]);

  useEffect(() => {
    if (phase !== "main") return;
    const onErr = (ev: ErrorEvent) => {
      void dataApi
        .obsReportJsError({
          message: ev.message || "error",
          source: ev.filename ?? null,
          lineno: ev.lineno ?? null,
          colno: ev.colno ?? null,
          stack: ev.error?.stack ?? null,
        })
        .catch(() => {});
    };
    const onRej = (ev: PromiseRejectionEvent) => {
      const reason = ev.reason;
      const stack =
        typeof reason === "object" && reason !== null && "stack" in reason
          ? String((reason as { stack?: string }).stack)
          : null;
      void dataApi
        .obsReportJsError({
          message: typeof reason === "string" ? reason : String(reason),
          stack,
        })
        .catch(() => {});
    };
    window.addEventListener("error", onErr);
    window.addEventListener("unhandledrejection", onRej);
    return () => {
      window.removeEventListener("error", onErr);
      window.removeEventListener("unhandledrejection", onRej);
    };
  }, [phase]);

  useEffect(() => {
    if (phase !== "main") return;
    const onVis = () => {
      if (document.visibilityState === "hidden") {
        void authApi.lock().then(() => setPhase("locked"));
      }
    };
    document.addEventListener("visibilitychange", onVis);
    return () => document.removeEventListener("visibilitychange", onVis);
  }, [phase]);

  const lockNow = () => {
    void authApi.lock().then(() => setPhase("locked"));
  };

  const showGlobalHeader = phase !== "main";

  const shellProps = {
    activeTab: mainTab,
    appLanguage: i18n.resolvedLanguage ?? "ru",
    onAppLanguageChange: (lng: string) => void i18n.changeLanguage(lng),
    onNavigate: (tab: "home" | "security" | "data" | "chat") => setMainTab(tab),
    onLock: lockNow,
  };

  return (
    <div className="app-root">
      {showGlobalHeader ? (
        <header className="app-header">
          <span className="app-brand">ExoTikA</span>
          <div className="app-header-actions">
            <select
              className="lang-select"
              aria-label="Language"
              value={i18n.resolvedLanguage ?? "ru"}
              onChange={(e) => void i18n.changeLanguage(e.target.value)}
            >
              <option value="ru">{t("lang.ru")}</option>
              <option value="en">{t("lang.en")}</option>
            </select>
          </div>
        </header>
      ) : null}

      {phase === "loading" ? (
        <p className="auth-muted" style={{ padding: "1.5rem", textAlign: "center" }}>
          {t("common.loading")}
        </p>
      ) : null}

      {phase === "setup" ? <SetupWizard onDone={() => setPhase("main")} /> : null}

      {phase === "locked" ? (
        recover ? (
          <RecoverPin
            onCancel={() => setRecover(false)}
            onReset={() => {
              setRecover(false);
              setBanner(t("auth.recoveryDone"));
            }}
          />
        ) : (
          <UnlockScreen
            banner={banner}
            onDismissBanner={() => setBanner(null)}
            onUnlocked={() => {
              setBanner(null);
              setPhase("main");
            }}
            onRecover={() => setRecover(true)}
          />
        )
      ) : null}

      {phase === "main" && mainTab === "chat" ? (
        <ChatScreen
          appLanguage={i18n.resolvedLanguage ?? "ru"}
          onAppLanguageChange={(lng) => void i18n.changeLanguage(lng)}
          onAppNavigate={(tab) => setMainTab(tab)}
          onLock={lockNow}
        />
      ) : null}

      {phase === "main" && mainTab === "home" ? (
        <MainAppShell {...shellProps}>
          <HomeScreen onOpen={(tab) => setMainTab(tab)} />
        </MainAppShell>
      ) : null}

      {phase === "main" && mainTab === "security" ? (
        <MainAppShell {...shellProps}>
          <SecuritySettings onBack={() => setMainTab("home")} />
        </MainAppShell>
      ) : null}

      {phase === "main" && mainTab === "data" ? (
        <MainAppShell {...shellProps}>
          <DataBackupPanel onBack={() => setMainTab("home")} />
        </MainAppShell>
      ) : null}
    </div>
  );
}
