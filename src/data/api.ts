import { ipcInvoke } from "../auth/api";

export interface PathsDto {
  dbPath: string;
  appBackupDir: string;
  logsDir: string;
  crashDir: string;
}

export interface UserProfileDto {
  displayName: string | null;
  uiLanguage: string;
  tonePreset: string | null;
}

export interface BackupFileDto {
  path: string;
  fileName: string;
  modifiedRfc3339: string | null;
}

export interface BackupStatusDto {
  dbPath: string;
  appBackupDir: string;
  userBackupPath: string | null;
  lastRunAt: string | null;
  lastFulfilledSunday: string | null;
  localBackups: BackupFileDto[];
  userBackups: BackupFileDto[];
}

export interface ObsSettingsDto {
  appLogEnabled: boolean;
  telemetryOptIn: boolean;
  updateAutoInstall: boolean;
  updateDeferToNextLaunch: boolean;
}

export interface ObsSettingsPatch {
  appLogEnabled?: boolean;
  telemetryOptIn?: boolean;
  updateAutoInstall?: boolean;
  updateDeferToNextLaunch?: boolean;
}

export interface BackupRunResult {
  paths: string[];
  fulfilledSunday: string;
}

export const dataApi = {
  dbOpen: () => ipcInvoke<void>("data_db_open"),
  schemaVersion: () => ipcInvoke<number>("data_schema_version"),
  paths: () => ipcInvoke<PathsDto>("data_paths"),
  userProfile: () => ipcInvoke<UserProfileDto>("data_user_profile_get"),
  backupStatus: () => ipcInvoke<BackupStatusDto>("data_backup_status"),
  backupSetUserPath: (path: string | null) =>
    ipcInvoke<void>("data_backup_set_user_path", { path }),
  backupRunNow: () => ipcInvoke<BackupRunResult>("data_backup_run_now"),
  backupTick: () => ipcInvoke<BackupRunResult | null>("data_backup_tick"),
  backupRestore: (fromPath: string) =>
    ipcInvoke<void>("data_backup_restore", { fromPath }),
  obsSettingsGet: () => ipcInvoke<ObsSettingsDto>("obs_settings_get"),
  obsSettingsSet: (patch: ObsSettingsPatch) =>
    ipcInvoke<void>("obs_settings_set", { patch }),
  obsOpenLogsFolder: () => ipcInvoke<void>("obs_open_logs_folder"),
  obsClearLogs: () => ipcInvoke<void>("obs_clear_logs"),
  obsReportJsError: (payload: {
    message: string;
    source?: string | null;
    lineno?: number | null;
    colno?: number | null;
    stack?: string | null;
  }) => ipcInvoke<void>("obs_report_js_error", payload),
};
