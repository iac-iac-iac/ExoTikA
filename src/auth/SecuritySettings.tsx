import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { authApi } from "./api";

const TIMEOUT_OPTIONS = [5, 10, 15, 30, 60, 120, 240];

export function SecuritySettings({ onBack }: { onBack: () => void }) {
  const { t } = useTranslation();
  const [minutes, setMinutes] = useState(15);
  const [masterPw, setMasterPw] = useState("");
  const [newPin, setNewPin] = useState("");
  const [newPin2, setNewPin2] = useState("");
  const [rotatePw, setRotatePw] = useState("");
  const [newRecovery, setNewRecovery] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);

  useEffect(() => {
    void authApi.getLockSettings().then((s) => setMinutes(s.lockTimeoutMinutes));
  }, []);

  const saveTimeout = async () => {
    setErr(null);
    setOk(null);
    try {
      await authApi.setLockTimeout(minutes);
      setOk(t("common.save"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const changePin = async () => {
    setErr(null);
    setOk(null);
    try {
      await authApi.changePin(masterPw, newPin, newPin2);
      setMasterPw("");
      setNewPin("");
      setNewPin2("");
      setOk(t("auth.pinChanged"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const rotateRecovery = async () => {
    setErr(null);
    setOk(null);
    try {
      const r = await authApi.rotateRecovery(rotatePw);
      setRotatePw("");
      setNewRecovery(r.recoveryKeyDisplay);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="exo-page">
      <div className="exo-page-inner">
        <header className="exo-page-header">
          <div className="exo-page-title-row">
            <div className="exo-page-icon-wrap" aria-hidden>
              <span className="material-symbols-outlined">shield</span>
            </div>
            <div>
              <h1 className="exo-page-title">{t("auth.securityTitle")}</h1>
              <p className="exo-page-lead">{t("auth.securityLead")}</p>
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
        {ok ? <p className="auth-ok exo-banner">{ok}</p> : null}

        <div className="exo-card">
          <label className="auth-label">
            {t("auth.lockTimeout")}
            <select className="auth-input lang-select" value={minutes} onChange={(e) => setMinutes(Number(e.target.value))}>
              {TIMEOUT_OPTIONS.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
          </label>
          <button type="button" className="auth-btn primary" onClick={() => void saveTimeout()}>
            {t("common.save")}
          </button>
        </div>

        <div className="exo-card">
          <h2 className="exo-card-title">{t("auth.changePin")}</h2>
          <label className="auth-label">
            {t("auth.currentMasterForPin")}
            <input type="password" className="auth-input" value={masterPw} onChange={(e) => setMasterPw(e.target.value)} />
          </label>
          <label className="auth-label">
            {t("auth.newPin")}
            <input
              type="password"
              className="auth-input mono"
              inputMode="numeric"
              maxLength={6}
              value={newPin}
              onChange={(e) => setNewPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
            />
          </label>
          <label className="auth-label">
            {t("auth.newPinConfirm")}
            <input
              type="password"
              className="auth-input mono"
              inputMode="numeric"
              maxLength={6}
              value={newPin2}
              onChange={(e) => setNewPin2(e.target.value.replace(/\D/g, "").slice(0, 6))}
            />
          </label>
          <button type="button" className="auth-btn" onClick={() => void changePin()}>
            {t("auth.changePin")}
          </button>
        </div>

        <div className="exo-card">
          <h2 className="exo-card-title">{t("auth.rotateRecovery")}</h2>
          <p className="auth-muted exo-card-hint">{t("auth.rotateRecoveryWarn")}</p>
          <label className="auth-label">
            {t("auth.masterPassword")}
            <input type="password" className="auth-input" value={rotatePw} onChange={(e) => setRotatePw(e.target.value)} />
          </label>
          <button type="button" className="auth-btn secondary" onClick={() => void rotateRecovery()}>
            {t("auth.rotateRecovery")}
          </button>
          {newRecovery ? (
            <div className="auth-recovery-box" style={{ marginTop: "0.85rem" }}>
              <p className="auth-muted">{t("auth.showNewRecovery")}</p>
              <pre className="auth-recovery mono">{newRecovery}</pre>
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}
