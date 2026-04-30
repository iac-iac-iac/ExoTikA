/// <reference types="vite/client" />

/** Present only in the Tauri webview, not in a normal browser at dev URL. */
interface Window {
  __TAURI_INTERNALS__?: {
    invoke: <T>(cmd: string, args?: object, options?: unknown) => Promise<T>;
  };
}
