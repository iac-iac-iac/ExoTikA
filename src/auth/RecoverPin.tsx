import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { authApi } from "./api";

export function RecoverPin({ onCancel, onReset }: { onCancel: () => void; onReset: () => void }) {
  const { t } = useTranslation();
  const [mode, setMode] = useState<"secret" | "key">("secret");
  const [hint, setHint] = useState("");
  const [masterPassword, setMasterPassword] = useState("");
  const [secretAnswer, setSecretAnswer] = useState("");
  const [recoveryKey, setRecoveryKey] = useState("");
  const [newPin, setNewPin] = useState("");
  const [newPinConfirm, setNewPinConfirm] = useState("");
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    void authApi.getSecretHint().then(setHint);
  }, []);

  const submit = async () => {
    setErr(null);
    try {
      if (mode === "secret") {
        await authApi.recoverWithSecret(masterPassword, secretAnswer, newPin, newPinConfirm);
      } else {
        await authApi.recoverWithKey(masterPassword, recoveryKey, newPin, newPinConfirm);
      }
      onReset();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="auth-panel">
      <h1 className="auth-title">{t("auth.recoverTitle")}</h1>
      {err ? <p className="auth-err">{err}</p> : null}

      <div className="auth-tabs">
        <button
          type="button"
          className={mode === "secret" ? "auth-tab active" : "auth-tab"}
          onClick={() => setMode("secret")}
        >
          {t("auth.recoverHintSecret")}
        </button>
        <button
          type="button"
          className={mode === "key" ? "auth-tab active" : "auth-tab"}
          onClick={() => setMode("key")}
        >
          {t("auth.recoverHintKey")}
        </button>
      </div>

      {mode === "secret" ? <p className="auth-muted">{hint}</p> : null}

      <div className="auth-fields">
        <label className="auth-label">
          {t("auth.masterPassword")}
          <input
            type="password"
            className="auth-input"
            value={masterPassword}
            onChange={(e) => setMasterPassword(e.target.value)}
          />
        </label>
        {mode === "secret" ? (
          <label className="auth-label">
            {t("auth.secretAnswer")}
            <input
              className="auth-input"
              value={secretAnswer}
              onChange={(e) => setSecretAnswer(e.target.value)}
            />
          </label>
        ) : (
          <label className="auth-label">
            {t("auth.recoveryKey")}
            <input
              className="auth-input mono"
              value={recoveryKey}
              onChange={(e) => setRecoveryKey(e.target.value)}
            />
          </label>
        )}
        <label className="auth-label">
          {t("auth.newPin")}
          <input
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
            className="auth-input mono"
            inputMode="numeric"
            maxLength={6}
            value={newPinConfirm}
            onChange={(e) => setNewPinConfirm(e.target.value.replace(/\D/g, "").slice(0, 6))}
          />
        </label>
        <div className="auth-row">
          <button type="button" className="auth-btn" onClick={onCancel}>
            {t("common.cancel")}
          </button>
          <button type="button" className="auth-btn primary" onClick={() => void submit()}>
            {t("auth.submitRecover")}
          </button>
        </div>
      </div>
    </div>
  );
}
