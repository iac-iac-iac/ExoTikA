import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";

import type { BackupStatusDto, ObsSettingsDto, ObsSettingsPatch, PathsDto } from "./api";
import { dataApi } from "./api";

export function DataBackupPanel({ onBack }: { onBack: () => void }) {
  const { t } = useTranslation();
  const [st, setSt] = useState<BackupStatusDto | null>(null);
  const [paths, setPaths] = useState<PathsDto | null>(null);
  const [obs, setObs] = useState<ObsSettingsDto | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(async () => {
    setErr(null);
    try {
      setSt(await dataApi.backupStatus());
    } catch (e) {
      setSt(null);
      setErr(e instanceof Error ? e.message : String(e));
    }
    try {
      setPaths(await dataApi.paths());
    } catch {
      setPaths(null);
    }
    try {
      setObs(await dataApi.obsSettingsGet());
    } catch {
      setObs(null);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const pickUserFolder = async () => {
    setErr(null);
    try {
      const selected = await open({ directory: true, multiple: false, title: t("data.pickBackupFolder") });
      const path = typeof selected === "string" ? selected : Array.isArray(selected) ? selected[0] : null;
      if (path) {
        await dataApi.backupSetUserPath(path);
        await refresh();
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const clearUserFolder = async () => {
    setBusy(true);
    setErr(null);
    try {
      await dataApi.backupSetUserPath(null);
      await refresh();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const backupNow = async () => {
    setBusy(true);
    setErr(null);
    try {
      await dataApi.backupRunNow();
      await refresh();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const restoreFrom = async (fromPath: string) => {
    if (!window.confirm(t("data.restoreConfirm"))) return;
    setBusy(true);
    setErr(null);
    try {
      await dataApi.backupRestore(fromPath);
      await refresh();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const patchObs = async (patch: ObsSettingsPatch) => {
    setErr(null);
    try {
      await dataApi.obsSettingsSet(patch);
      await refresh();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const openLogs = async () => {
    setErr(null);
    try {
      await dataApi.obsOpenLogsFolder();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const clearLogsDisk = async () => {
    if (!window.confirm(t("data.clearLogsConfirm"))) return;
    setErr(null);
    try {
      await dataApi.obsClearLogs();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const checkUpdates = async () => {
    setBusy(true);
    setErr(null);
    try {
      const { check } = await import("@tauri-apps/plugin-updater");
      const u = await check();
      if (!u) {
        window.alert(t("data.updateNone"));
        return;
      }
      await u.downloadAndInstall();
      const { relaunch } = await import("@tauri-apps/plugin-process");
      await relaunch();
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErr(msg || t("data.updateCheckFailed"));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="exo-page exo-page-wide">
      <div className="exo-page-inner">
        <header className="exo-page-header">
          <div className="exo-page-title-row">
            <div className="exo-page-icon-wrap" aria-hidden>
              <span className="material-symbols-outlined">cloud_sync</span>
            </div>
            <div>
              <h1 className="exo-page-title">{t("data.title")}</h1>
              <p className="exo-page-lead">{t("data.intro")}</p>
            </div>
          </div>
          <button type="button" className="exo-text-btn" onClick={onBack}>
            <span className="material-symbols-outlined" style={{ fontSize: "18px" }}>
              arrow_back
            </span>
            {t("common.back")}
          </button>
        </header>

        {err ? <p className="auth-err exo-banner">{err}</p> : null}

        <div className="exo-card">
          <h2 className="exo-card-title">{t("data.pathsTitle")}</h2>
          {st ? (
            <>
              <p className="exo-kv">
                <span className="exo-kv-k">{t("data.dbPath")}</span>
                <span className="exo-kv-v">{st.dbPath}</span>
              </p>
              <p className="exo-kv">
                <span className="exo-kv-k">{t("data.appBackupDir")}</span>
                <span className="exo-kv-v">{st.appBackupDir}</span>
              </p>
              <p className="exo-kv">
                <span className="exo-kv-k">{t("data.userBackupPath")}</span>
                <span className="exo-kv-v">{st.userBackupPath ?? "—"}</span>
              </p>
              <p className="exo-kv">
                <span className="exo-kv-k">{t("data.lastRun")}</span>
                <span className="exo-kv-v">{st.lastRunAt ?? "—"}</span>
              </p>
              <p className="exo-kv">
                <span className="exo-kv-k">{t("data.lastFulfilledSunday")}</span>
                <span className="exo-kv-v">{st.lastFulfilledSunday ?? "—"}</span>
              </p>
            </>
          ) : (
            <p className="auth-muted">{t("common.loading")}</p>
          )}
          {paths ? (
            <>
              <p className="exo-kv">
                <span className="exo-kv-k">{t("data.logsDir")}</span>
                <span className="exo-kv-v">{paths.logsDir}</span>
              </p>
              <p className="exo-kv">
                <span className="exo-kv-k">{t("data.crashDir")}</span>
                <span className="exo-kv-v">{paths.crashDir}</span>
              </p>
            </>
          ) : null}
        </div>

        <div className="exo-card">
          <h2 className="exo-card-title">{t("data.opsTitle")}</h2>
          <p className="auth-muted exo-card-hint">{t("data.opsIntro")}</p>
          {obs ? (
            <>
              <label className="auth-label">
                <input type="checkbox" checked={obs.appLogEnabled} onChange={(e) => void patchObs({ appLogEnabled: e.target.checked })} />{" "}
                {t("data.appFileLog")}
              </label>
              <label className="auth-label">
                <input type="checkbox" checked={obs.telemetryOptIn} onChange={(e) => void patchObs({ telemetryOptIn: e.target.checked })} />{" "}
                {t("data.telemetryOptIn")}
              </label>
              <label className="auth-label">
                <input type="checkbox" checked={obs.updateAutoInstall} onChange={(e) => void patchObs({ updateAutoInstall: e.target.checked })} />{" "}
                {t("data.updateAutoInstall")}
              </label>
              <label className="auth-label">
                <input type="checkbox" checked={obs.updateDeferToNextLaunch} onChange={(e) => void patchObs({ updateDeferToNextLaunch: e.target.checked })} />{" "}
                {t("data.updateDeferHint")}
              </label>
            </>
          ) : (
            <p className="auth-muted">{t("common.loading")}</p>
          )}
          <div className="exo-btn-row">
            <button type="button" className="auth-btn secondary" disabled={busy} onClick={() => void openLogs()}>
              {t("data.openLogsFolder")}
            </button>
            <button type="button" className="auth-btn secondary" disabled={busy} onClick={() => void clearLogsDisk()}>
              {t("data.clearLogs")}
            </button>
            <button type="button" className="auth-btn" disabled={busy} onClick={() => void checkUpdates()}>
              {t("data.checkUpdates")}
            </button>
          </div>
        </div>

        <div className="exo-card">
          <h2 className="exo-card-title">{t("data.backupActionsTitle")}</h2>
          <div className="exo-btn-row">
            <button type="button" className="auth-btn" disabled={busy} onClick={() => void pickUserFolder()}>
              {t("data.chooseFolder")}
            </button>
            <button type="button" className="auth-btn secondary" disabled={busy} onClick={() => void clearUserFolder()}>
              {t("data.clearFolder")}
            </button>
            <button type="button" className="auth-btn primary" disabled={busy} onClick={() => void backupNow()}>
              {t("data.backupNow")}
            </button>
            <button type="button" className="auth-btn secondary" disabled={busy} onClick={() => void refresh()}>
              {t("data.refresh")}
            </button>
          </div>
        </div>

        {st && st.localBackups.length > 0 ? (
          <div className="exo-card">
            <h2 className="exo-card-title">{t("data.localCopies")}</h2>
            <ul className="backup-list">
              {st.localBackups.map((b) => (
                <li key={b.path}>
                  <span className="backup-file-name">{b.fileName}</span>
                  <span className="auth-muted backup-meta">{b.modifiedRfc3339 ?? ""}</span>
                  <button type="button" className="auth-btn sm secondary" disabled={busy} onClick={() => void restoreFrom(b.path)}>
                    {t("data.restore")}
                  </button>
                </li>
              ))}
            </ul>
          </div>
        ) : null}

        {st && st.userBackups.length > 0 ? (
          <div className="exo-card">
            <h2 className="exo-card-title">{t("data.userCopies")}</h2>
            <ul className="backup-list">
              {st.userBackups.map((b) => (
                <li key={b.path}>
                  <span className="backup-file-name">{b.fileName}</span>
                  <span className="auth-muted backup-meta">{b.modifiedRfc3339 ?? ""}</span>
                  <button type="button" className="auth-btn sm secondary" disabled={busy} onClick={() => void restoreFrom(b.path)}>
                    {t("data.restore")}
                  </button>
                </li>
              ))}
            </ul>
          </div>
        ) : null}
      </div>
    </div>
  );
}
