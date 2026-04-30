const IPC_UNAVAILABLE =
  "Tauri is not available (window.__TAURI_INTERNALS__). " +
  "Run `npm run tauri dev` and use the ExoTikA desktop window — not a browser tab at http://localhost:1420. " +
  "Браузер на localhost:1420 не поддерживает IPC; нужно окно приложения после `npm run tauri dev`.";

export async function ipcInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const internals = typeof window !== "undefined" ? window.__TAURI_INTERNALS__ : undefined;
  if (!internals?.invoke) {
    throw new Error(IPC_UNAVAILABLE);
  }
  return internals.invoke<T>(cmd, args);
}

export interface SessionStatus {
  locked: boolean;
  pinRequiresFullPassword: boolean;
}

export interface CompleteSetupResponse {
  recoveryKeyDisplay: string;
}

export interface LockSettings {
  lockTimeoutMinutes: number;
  pinFailedAttempts: number;
  pinRequiresFullPassword: boolean;
}

export interface CompleteSetupRequest {
  masterPassword: string;
  masterPasswordConfirm: string;
  secretQuestionHint: string;
  secretAnswer: string;
  secretAnswerConfirm: string;
  pin: string;
  pinConfirm: string;
}

export const authApi = {
  isSetup: () => ipcInvoke<boolean>("auth_is_setup"),
  completeSetup: (req: CompleteSetupRequest) =>
    ipcInvoke<CompleteSetupResponse>("auth_complete_setup", { req }),
  lock: () => ipcInvoke<void>("auth_lock"),
  unlockPin: (pin: string) => ipcInvoke<void>("auth_unlock_pin", { pin }),
  unlockPassword: (password: string) => ipcInvoke<void>("auth_unlock_password", { password }),
  activityTick: (userActive: boolean) =>
    ipcInvoke<SessionStatus>("auth_activity_tick", { userActive }),
  verifyMaster: (password: string) =>
    ipcInvoke<boolean>("auth_verify_master_password", { password }),
  changePin: (password: string, newPin: string, newPinConfirm: string) =>
    ipcInvoke<void>("auth_change_pin", { password, newPin, newPinConfirm }),
  recoverWithSecret: (
    masterPassword: string,
    secretAnswer: string,
    newPin: string,
    newPinConfirm: string,
  ) =>
    ipcInvoke<void>("auth_recover_pin_with_secret", {
      masterPassword,
      secretAnswer,
      newPin,
      newPinConfirm,
    }),
  recoverWithKey: (
    masterPassword: string,
    recoveryKey: string,
    newPin: string,
    newPinConfirm: string,
  ) =>
    ipcInvoke<void>("auth_recover_pin_with_key", {
      masterPassword,
      recoveryKey,
      newPin,
      newPinConfirm,
    }),
  rotateRecovery: (password: string) =>
    ipcInvoke<{ recoveryKeyDisplay: string }>("auth_rotate_recovery_key", { password }),
  getSecretHint: () => ipcInvoke<string>("auth_get_secret_hint"),
  getLockSettings: () => ipcInvoke<LockSettings>("auth_get_lock_settings"),
  setLockTimeout: (lockTimeoutMinutes: number) =>
    ipcInvoke<void>("auth_set_lock_timeout", { lockTimeoutMinutes }),
};
