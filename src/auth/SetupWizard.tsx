import { useState } from "react";
import { useTranslation } from "react-i18next";

import { authApi } from "./api";

export function SetupWizard({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation();
  const [step, setStep] = useState(0);
  const [masterPassword, setMasterPassword] = useState("");
  const [masterPasswordConfirm, setMasterPasswordConfirm] = useState("");
  const [secretQuestionHint, setSecretQuestionHint] = useState("");
  const [secretAnswer, setSecretAnswer] = useState("");
  const [secretAnswerConfirm, setSecretAnswerConfirm] = useState("");
  const [pin, setPin] = useState("");
  const [pinConfirm, setPinConfirm] = useState("");
  const [recoveryDisplay, setRecoveryDisplay] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const nextFromPassword = () => {
    setErr(null);
    if (masterPassword.length < 10 || masterPassword !== masterPasswordConfirm) {
      setErr(t("auth.invalidForm"));
      return;
    }
    setStep(1);
  };

  const nextFromSecret = () => {
    setErr(null);
    if (!secretQuestionHint.trim() || secretAnswer !== secretAnswerConfirm) {
      setErr(t("auth.invalidForm"));
      return;
    }
    setStep(2);
  };

  const submitPins = async () => {
    setErr(null);
    if (pin.length !== 6 || pin !== pinConfirm || !/^\d{6}$/.test(pin)) {
      setErr(t("auth.invalidForm"));
      return;
    }
    setBusy(true);
    try {
      const res = await authApi.completeSetup({
        masterPassword,
        masterPasswordConfirm,
        secretQuestionHint: secretQuestionHint.trim(),
        secretAnswer,
        secretAnswerConfirm,
        pin,
        pinConfirm,
      });
      setRecoveryDisplay(res.recoveryKeyDisplay);
      setStep(3);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="auth-panel">
      <h1 className="auth-title">{t("auth.setupTitle")}</h1>
      {err ? <p className="auth-err">{err}</p> : null}

      {step === 0 ? (
        <div className="auth-fields">
          <label className="auth-label">
            {t("auth.setupPassword")}
            <input
              type="password"
              className="auth-input"
              value={masterPassword}
              onChange={(e) => setMasterPassword(e.target.value)}
              autoComplete="new-password"
            />
          </label>
          <label className="auth-label">
            {t("auth.setupPasswordConfirm")}
            <input
              type="password"
              className="auth-input"
              value={masterPasswordConfirm}
              onChange={(e) => setMasterPasswordConfirm(e.target.value)}
              autoComplete="new-password"
            />
          </label>
          <button type="button" className="auth-btn primary" onClick={nextFromPassword}>
            {t("common.continue")}
          </button>
        </div>
      ) : null}

      {step === 1 ? (
        <div className="auth-fields">
          <label className="auth-label">
            {t("auth.setupHint")}
            <input
              className="auth-input"
              value={secretQuestionHint}
              onChange={(e) => setSecretQuestionHint(e.target.value)}
            />
          </label>
          <label className="auth-label">
            {t("auth.setupSecretAnswer")}
            <input
              type="password"
              className="auth-input"
              value={secretAnswer}
              onChange={(e) => setSecretAnswer(e.target.value)}
              autoComplete="off"
            />
          </label>
          <label className="auth-label">
            {t("auth.setupSecretConfirm")}
            <input
              type="password"
              className="auth-input"
              value={secretAnswerConfirm}
              onChange={(e) => setSecretAnswerConfirm(e.target.value)}
              autoComplete="off"
            />
          </label>
          <div className="auth-row">
            <button type="button" className="auth-btn" onClick={() => setStep(0)}>
              {t("common.back")}
            </button>
            <button type="button" className="auth-btn primary" onClick={nextFromSecret}>
              {t("common.continue")}
            </button>
          </div>
        </div>
      ) : null}

      {step === 2 ? (
        <div className="auth-fields">
          <label className="auth-label">
            {t("auth.setupPin")}
            <input
              className="auth-input mono"
              inputMode="numeric"
              maxLength={6}
              value={pin}
              onChange={(e) => setPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
              autoComplete="off"
            />
          </label>
          <label className="auth-label">
            {t("auth.setupPinConfirm")}
            <input
              className="auth-input mono"
              inputMode="numeric"
              maxLength={6}
              value={pinConfirm}
              onChange={(e) => setPinConfirm(e.target.value.replace(/\D/g, "").slice(0, 6))}
              autoComplete="off"
            />
          </label>
          <div className="auth-row">
            <button type="button" className="auth-btn" onClick={() => setStep(1)}>
              {t("common.back")}
            </button>
            <button
              type="button"
              className="auth-btn primary"
              disabled={busy}
              onClick={() => void submitPins()}
            >
              {t("auth.setupFinish")}
            </button>
          </div>
        </div>
      ) : null}

      {step === 3 ? (
        <div className="auth-fields">
          <h2 className="auth-subtitle">{t("auth.recoverySave")}</h2>
          <p className="auth-muted">{t("auth.recoveryWarn")}</p>
          <pre className="auth-recovery mono">{recoveryDisplay}</pre>
          <button type="button" className="auth-btn primary" onClick={() => onDone()}>
            {t("auth.recoveryAck")}
          </button>
        </div>
      ) : null}
    </div>
  );
}
