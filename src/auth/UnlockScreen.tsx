import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { authApi } from "./api";

export function UnlockScreen({
  banner,
  onDismissBanner,
  onUnlocked,
  onRecover,
}: {
  banner: string | null;
  onDismissBanner: () => void;
  onUnlocked: () => void;
  onRecover: () => void;
}) {
  const { t } = useTranslation();
  const [pin, setPin] = useState("");
  const [password, setPassword] = useState("");
  const [needPw, setNeedPw] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [dotShake, setDotShake] = useState(false);

  useEffect(() => {
    void authApi.getLockSettings().then((s) => setNeedPw(s.pinRequiresFullPassword));
  }, []);

  const submitPin = useCallback(
    async (code: string) => {
      if (code.length !== 6) return;
      setErr(null);
      try {
        await authApi.unlockPin(code);
        onUnlocked();
      } catch (e) {
        setErr(e instanceof Error ? e.message : String(e));
        setPin("");
        setDotShake(true);
        window.setTimeout(() => setDotShake(false), 480);
      }
    },
    [onUnlocked],
  );

  const submitPw = async () => {
    setErr(null);
    try {
      await authApi.unlockPassword(password);
      onUnlocked();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const appendDigit = (d: string) => {
    if (pin.length >= 6) return;
    const next = pin + d;
    setPin(next);
    if (next.length === 6) {
      void submitPin(next);
    }
  };

  const backspace = () => {
    setPin((p) => p.slice(0, -1));
    setErr(null);
  };

  const digits = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

  return (
    <div className="unlock-screen">
      <div className="unlock-card">
        <div className="unlock-card-header">
          <div className="unlock-icon-wrap" aria-hidden>
            <span className="material-symbols-outlined" style={{ fontSize: "26px" }}>
              lock_open
            </span>
          </div>
          <h1 className="unlock-title">{t("auth.unlockTitle")}</h1>
        </div>

        {banner ? (
          <p className="auth-ok">
            {banner}{" "}
            <button type="button" className="auth-btn link" onClick={onDismissBanner}>
              ×
            </button>
          </p>
        ) : null}

        {needPw ? <p className="auth-muted">{t("auth.useMasterPassword")}</p> : null}
        {err ? <p className="auth-err">{err}</p> : null}

        {!needPw ? (
          <>
            <p className="auth-muted" style={{ textAlign: "center", marginBottom: "0.25rem" }}>
              {t("auth.pinLabel")}
            </p>
            <div className="unlock-pin-dots" aria-hidden>
              {Array.from({ length: 6 }).map((_, i) => (
                <span key={i} className={`unlock-pin-dot ${i < pin.length ? "filled" : ""} ${dotShake ? "error-shake" : ""}`} />
              ))}
            </div>
            <input
              className="unlock-sr-only"
              type="text"
              inputMode="numeric"
              autoComplete="one-time-code"
              value={pin}
              aria-label={t("auth.pinLabel")}
              onChange={(e) => {
                const v = e.target.value.replace(/\D/g, "").slice(0, 6);
                setPin(v);
                setErr(null);
                if (v.length === 6) void submitPin(v);
              }}
            />
            <div className="pin-keypad">
              {digits.map((d) => (
                <button key={d} type="button" className="pin-key" onClick={() => appendDigit(d)}>
                  {d}
                </button>
              ))}
            </div>
            <div className="pin-keypad-row4">
              <button type="button" className="pin-key pin-key-back" onClick={backspace} aria-label={t("ui.pinBackspace")}>
                <span className="material-symbols-outlined">backspace</span>
              </button>
              <button type="button" className="pin-key" onClick={() => appendDigit("0")}>
                0
              </button>
            </div>
            <div className="unlock-forgot">
              <button type="button" className="auth-btn link" onClick={onRecover}>
                {t("auth.forgotPin")}
              </button>
            </div>
          </>
        ) : (
          <div className="auth-fields">
            <label className="auth-label">
              {t("auth.masterPassword")}
              <input
                type="password"
                className="auth-input"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && void submitPw()}
              />
            </label>
            <button type="button" className="auth-btn primary" onClick={() => void submitPw()}>
              {t("auth.unlock")}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
