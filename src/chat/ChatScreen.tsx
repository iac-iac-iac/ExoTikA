import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import {
  chatApi,
  type ChatMessage,
  type ChatSettings,
  type ChatThread,
  type OrModel,
  type RawNote,
  type SendResult,
  type UsageTotals,
} from "./api";
import { MemoryScreen } from "../memory/MemoryScreen";
import {
  MEMORY_DOMAIN_KEYS,
  memoryApi,
  type MemoryCandidate,
  type MemoryDomainKey,
} from "../memory/api";
import { useTheme } from "../theme/ThemeContext";
import type { ThemePreset } from "../theme/themeStorage";

type ChatView = "chat" | "notes" | "settings" | "memory";

export type ChatScreenProps = {
  appLanguage: string;
  onAppLanguageChange: (lng: string) => void;
  onAppNavigate: (tab: "home" | "security" | "data") => void;
  onLock: () => void;
};

export function ChatScreen({ appLanguage, onAppLanguageChange, onAppNavigate, onLock }: ChatScreenProps) {
  const { t } = useTranslation();
  const { preset, setPreset, reducedMotion, setReducedMotion } = useTheme();
  const [view, setView] = useState<ChatView>("chat");
  const [threads, setThreads] = useState<ChatThread[]>([]);
  const [threadId, setThreadId] = useState<number | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [lastSend, setLastSend] = useState<SendResult | null>(null);
  const [totals, setTotals] = useState<UsageTotals | null>(null);
  const [settings, setSettings] = useState<ChatSettings | null>(null);
  const [apiConfigured, setApiConfigured] = useState(false);
  const [models, setModels] = useState<OrModel[]>([]);
  const [modelsLoading, setModelsLoading] = useState(false);
  const [embeddingModels, setEmbeddingModels] = useState<OrModel[]>([]);
  const [embeddingModelsLoading, setEmbeddingModelsLoading] = useState(false);
  const [apiKeyDraft, setApiKeyDraft] = useState("");
  const [noteBody, setNoteBody] = useState("");
  const [rawNotes, setRawNotes] = useState<RawNote[]>([]);
  const [candidates, setCandidates] = useState<MemoryCandidate[]>([]);
  const [companionDraft, setCompanionDraft] = useState("");
  const [assistantDraft, setAssistantDraft] = useState("");
  const [embeddingDraft, setEmbeddingDraft] = useState("");

  const refreshTotals = useCallback(() => {
    void chatApi.usageTotals().then(setTotals).catch(() => {});
  }, []);

  const refreshThreads = useCallback(async () => {
    const list = await chatApi.threadsList();
    setThreads(list);
    if (list.length === 0) {
      const id = await chatApi.threadCreate(null);
      setThreads([{ id, title: null, updatedAt: new Date().toISOString() }]);
      setThreadId(id);
      return;
    }
    setThreadId((prev) => {
      if (prev != null && list.some((x) => x.id === prev)) return prev;
      return list[0].id;
    });
  }, []);

  const refreshMessages = useCallback(async (tid: number) => {
    setMessages(await chatApi.messagesList(tid));
  }, []);

  const refreshCandidates = useCallback(async (tid: number | null) => {
    if (tid == null) {
      setCandidates([]);
      return;
    }
    try {
      setCandidates(await memoryApi.candidatesPending(tid));
    } catch {
      setCandidates([]);
    }
  }, []);

  const refreshSettings = useCallback(async () => {
    setSettings(await chatApi.settingsGet());
  }, []);

  useEffect(() => {
    if (settings) {
      setCompanionDraft(settings.companionInstructions ?? "");
      setAssistantDraft(settings.assistantDisplayName ?? "");
      setEmbeddingDraft(settings.embeddingModelId ?? "");
    }
  }, [settings]);

  const refreshNotes = useCallback(async () => {
    setRawNotes(await chatApi.rawNotesList());
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        const st = await chatApi.openrouterStatus();
        setApiConfigured(st.configured);
        await refreshSettings();
        refreshTotals();
        await refreshThreads();
      } catch (e) {
        setErr(e instanceof Error ? e.message : String(e));
      }
    })();
  }, [refreshSettings, refreshThreads, refreshTotals]);

  useEffect(() => {
    if (threadId == null) return;
    void refreshMessages(threadId).catch(() => {});
  }, [threadId, refreshMessages]);

  useEffect(() => {
    void refreshCandidates(threadId);
  }, [threadId, refreshCandidates]);

  const canSend = useMemo(() => {
    if (!settings?.selectedModelId || !apiConfigured || busy) return false;
    return true;
  }, [settings, apiConfigured, busy]);

  const sendHint = useMemo(() => {
    if (!apiConfigured) return t("chat.needApiKey");
    if (!settings?.selectedModelId) return t("chat.needModel");
    return null;
  }, [apiConfigured, settings, t]);

  const assistantLabel = useMemo(() => {
    const n = settings?.assistantDisplayName?.trim();
    return n && n.length > 0 ? n : t("chat.roleAssistant");
  }, [settings?.assistantDisplayName, t]);

  const embeddingSelectValue = useMemo(
    () => (embeddingModels.some((m) => m.id === embeddingDraft) ? embeddingDraft : "__manual__"),
    [embeddingModels, embeddingDraft],
  );

  const onSend = async () => {
    if (threadId == null || !input.trim()) return;
    setBusy(true);
    setErr(null);
    setLastSend(null);
    try {
      const r = await chatApi.send(threadId, input.trim());
      setLastSend(r);
      setInput("");
      await refreshMessages(threadId);
      void memoryApi.suggestFromAssistant(r.assistantMessageId).then(() => refreshCandidates(threadId)).catch(() => {});
      refreshTotals();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
      if (threadId != null) await refreshMessages(threadId);
    } finally {
      setBusy(false);
    }
  };

  const onRetry = async (messageId: number) => {
    setBusy(true);
    setErr(null);
    try {
      const r = await chatApi.retryMessage(messageId);
      setLastSend(r);
      if (threadId != null) {
        await refreshMessages(threadId);
        void memoryApi.suggestFromAssistant(r.assistantMessageId).then(() => refreshCandidates(threadId)).catch(() => {});
      }
      refreshTotals();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
      if (threadId != null) await refreshMessages(threadId);
    } finally {
      setBusy(false);
    }
  };

  const onDeleteThread = async () => {
    if (threadId == null) return;
    if (!window.confirm(t("chat.deleteThreadConfirm"))) return;
    setErr(null);
    try {
      await chatApi.threadDelete(threadId);
      await refreshThreads();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onDeleteDraft = async (messageId: number) => {
    setErr(null);
    try {
      await chatApi.draftDelete(messageId);
      if (threadId != null) await refreshMessages(threadId);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onSubmitDraft = async (messageId: number) => {
    setBusy(true);
    setErr(null);
    try {
      const r = await chatApi.submitDraft(messageId);
      setLastSend(r);
      if (threadId != null) {
        await refreshMessages(threadId);
        void memoryApi.suggestFromAssistant(r.assistantMessageId).then(() => refreshCandidates(threadId)).catch(() => {});
      }
      refreshTotals();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
      if (threadId != null) await refreshMessages(threadId);
    } finally {
      setBusy(false);
    }
  };

  const saveCompanionHints = async () => {
    setErr(null);
    try {
      await chatApi.settingsSet({ companionInstructions: companionDraft });
      await refreshSettings();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const saveAssistantName = async () => {
    setErr(null);
    try {
      const v = assistantDraft.trim();
      await chatApi.settingsSet({ assistantDisplayName: v.length > 0 ? v : null });
      await refreshSettings();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const saveEmbeddingModel = async () => {
    setErr(null);
    try {
      const v = embeddingDraft.trim();
      await chatApi.settingsSet({ embeddingModelId: v.length > 0 ? v : "" });
      await refreshSettings();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const loadModels = async () => {
    setModelsLoading(true);
    setErr(null);
    try {
      setModels(await chatApi.modelsList());
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setModelsLoading(false);
    }
  };

  const loadEmbeddingModels = async () => {
    setEmbeddingModelsLoading(true);
    setErr(null);
    try {
      setEmbeddingModels(await chatApi.embeddingModelsList());
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setEmbeddingModelsLoading(false);
    }
  };

  useEffect(() => {
    if (view === "settings" && models.length === 0 && !modelsLoading) {
      void loadModels();
    }
    if (view === "settings" && embeddingModels.length === 0 && !embeddingModelsLoading) {
      void loadEmbeddingModels();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view]);

  const saveApiKey = async () => {
    setErr(null);
    try {
      await chatApi.openrouterSetKey(apiKeyDraft.trim());
      setApiKeyDraft("");
      setApiConfigured(true);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const clearApiKey = async () => {
    setErr(null);
    try {
      await chatApi.openrouterClearKey();
      setApiConfigured(false);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onSelectModel = async (id: string) => {
    const m = models.find((x) => x.id === id);
    setErr(null);
    try {
      await chatApi.settingsSet({
        selectedModelId: id,
        promptUsdPerMillion: m?.promptUsdPerMillion ?? undefined,
        completionUsdPerMillion: m?.completionUsdPerMillion ?? undefined,
      });
      await refreshSettings();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const saveRawNote = async () => {
    if (!noteBody.trim()) return;
    setErr(null);
    try {
      await chatApi.rawNoteCreate(noteBody.trim());
      setNoteBody("");
      await refreshNotes();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const noteToChat = async (noteId: number) => {
    if (threadId == null) return;
    setErr(null);
    try {
      await chatApi.rawNoteSendToChat(noteId, threadId);
      await refreshMessages(threadId);
      setView("chat");
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onDeleteNote = async (noteId: number) => {
    if (!window.confirm(t("chat.deleteNoteConfirm"))) return;
    setErr(null);
    try {
      await chatApi.rawNoteDelete(noteId);
      await refreshNotes();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onNewThread = () =>
    void chatApi.threadCreate(null).then(async (id) => {
      await refreshThreads();
      setThreadId(id);
    });

  return (
    <div className="chat-shell stitch-chat">
      <aside className="stitch-sidebar">
        <div className="stitch-brand">
          <div className="stitch-brand-logo" aria-hidden>
            <span className="material-symbols-outlined">forum</span>
          </div>
          <div>
            <div className="stitch-brand-name">ExoTikA</div>
            <div className="stitch-brand-tag">{t("chat.brandTagline")}</div>
          </div>
        </div>

        <button type="button" className="stitch-btn-new-thread" disabled={busy} onClick={onNewThread}>
          <span className="material-symbols-outlined">add</span>
          {t("chat.newThread")}
        </button>

        <nav className="stitch-nav" aria-label="Chat">
          <button
            type="button"
            className={view === "chat" ? "stitch-nav-item active" : "stitch-nav-item"}
            onClick={() => setView("chat")}
          >
            <span className="material-symbols-outlined">chat_bubble</span>
            {t("chat.tabChat")}
          </button>
          <button
            type="button"
            className={view === "notes" ? "stitch-nav-item active" : "stitch-nav-item"}
            onClick={() => {
              setView("notes");
              void refreshNotes();
            }}
          >
            <span className="material-symbols-outlined">edit_note</span>
            {t("chat.tabNotes")}
          </button>
          <button type="button" className={view === "memory" ? "stitch-nav-item active" : "stitch-nav-item"} onClick={() => setView("memory")}>
            <span className="material-symbols-outlined">menu_book</span>
            {t("memory.tab")}
          </button>
          <button type="button" className={view === "settings" ? "stitch-nav-item active" : "stitch-nav-item"} onClick={() => setView("settings")}>
            <span className="material-symbols-outlined">settings</span>
            {t("chat.tabSettings")}
          </button>
        </nav>

        <div className="stitch-sidebar-divider" />

        <nav className="stitch-nav stitch-nav-secondary" aria-label="App">
          <button type="button" className="stitch-nav-item" onClick={() => onAppNavigate("home")}>
            <span className="material-symbols-outlined">home</span>
            {t("common.home")}
          </button>
          <button type="button" className="stitch-nav-item" onClick={() => onAppNavigate("security")}>
            <span className="material-symbols-outlined">shield</span>
            {t("auth.securityTitle")}
          </button>
          <button type="button" className="stitch-nav-item" onClick={() => onAppNavigate("data")}>
            <span className="material-symbols-outlined">cloud_sync</span>
            {t("common.data")}
          </button>
        </nav>

        <div className="stitch-sidebar-spacer" />

        <div className="stitch-sidebar-footer">
          <select className="lang-select" aria-label="Language" value={appLanguage} onChange={(e) => onAppLanguageChange(e.target.value)}>
            <option value="ru">{t("lang.ru")}</option>
            <option value="en">{t("lang.en")}</option>
          </select>
          <button type="button" className="stitch-lock-btn" onClick={onLock}>
            <span className="material-symbols-outlined" style={{ fontSize: "18px" }}>
              lock
            </span>
            {t("common.lockNow")}
          </button>
        </div>
      </aside>

      <div className="stitch-body">
        <div className="chat-main stitch-main">
          <div className="stitch-main-top">
            <div className="chat-usage">
              {totals ? (
                <span className="chat-usage-txt">
                  Σ {totals.promptTokens + totals.completionTokens} tok
                  {totals.costUsd != null ? ` · ~$${totals.costUsd.toFixed(4)}` : ""}
                </span>
              ) : (
                <span className="auth-muted">{t("common.loading")}</span>
              )}
              {lastSend?.costUsd != null ? (
                <span className="chat-last-cost">
                  {t("chat.lastTurn")}: ~${lastSend.costUsd.toFixed(4)}
                  {settings?.currency === "rub" && lastSend.costRub != null ? ` · ≈${lastSend.costRub.toFixed(2)} ₽` : ""}
                </span>
              ) : null}
            </div>
            {sendHint ? <span className="chat-hint">{sendHint}</span> : null}
            {view === "chat" ? (
              <div className="stitch-thread-tools">
                <label className="auth-muted chat-thread-label">{t("chat.thread")}</label>
                <select className="lang-select chat-thread-select" value={threadId ?? ""} onChange={(e) => setThreadId(Number(e.target.value))}>
                  {threads.map((th) => (
                    <option key={th.id} value={th.id}>
                      {th.title || `#${th.id}`}
                    </option>
                  ))}
                </select>
                <button type="button" className="auth-btn sm secondary" disabled={busy} onClick={onNewThread}>
                  {t("chat.newThread")}
                </button>
                <button type="button" className="auth-btn sm secondary" disabled={busy || threadId == null} onClick={() => void onDeleteThread()}>
                  {t("chat.deleteThread")}
                </button>
              </div>
            ) : null}
          </div>

          {lastSend?.microfactShown ? (
            <div className="chat-microfact">
              <strong>{t("chat.microfact")}:</strong> {lastSend.microfactShown}
            </div>
          ) : null}

          {err ? <div className="auth-err chat-banner">{err}</div> : null}

          {view === "chat" ? (
            <>
              <div className="chat-messages">
                {messages.length === 0 ? (
                  <div className="chat-empty-state">
                    <span className="material-symbols-outlined">maps_ugc</span>
                    <h2 className="chat-empty-title">{t("chat.emptySessionTitle")}</h2>
                    <p className="chat-empty-hint">{t("chat.emptySessionHint")}</p>
                  </div>
                ) : null}
                {messages.map((m) => (
                  <div key={m.id} className={`chat-msg-row ${m.role} exo-anim-pause`}>
                    {m.role === "assistant" ? (
                      <div className="chat-msg-avatar assistant" aria-hidden>
                        <span className="material-symbols-outlined" style={{ fontSize: "18px" }}>
                          smart_toy
                        </span>
                      </div>
                    ) : null}
                    <div className="chat-msg-block">
                      <div className={`chat-msg chat-msg-${m.role}`}>
                        <div className="chat-msg-meta">
                          <span className="chat-msg-role">{m.role === "user" ? t("chat.roleUser") : assistantLabel}</span>
                          <MessageDeliveryStatus role={m.role} state={m.state} />
                          {m.role === "user" && (m.state === "queued" || m.state === "error") ? (
                            <button type="button" className="auth-btn sm" disabled={busy} onClick={() => void onRetry(m.id)}>
                              {t("chat.retry")}
                            </button>
                          ) : null}
                          {m.role === "user" && m.state === "draft" ? (
                            <>
                              <button type="button" className="auth-btn sm primary" disabled={busy || !canSend} onClick={() => void onSubmitDraft(m.id)}>
                                {t("chat.sendDraft")}
                              </button>
                              <button type="button" className="auth-btn sm secondary" disabled={busy} onClick={() => void onDeleteDraft(m.id)}>
                                {t("chat.deleteDraft")}
                              </button>
                            </>
                          ) : null}
                        </div>
                        <div className="chat-msg-body">{m.body}</div>
                      </div>
                      {m.role === "assistant" && m.state === "answered" ? (
                        <div className="chat-msg-candidates">
                          {candidates
                            .filter((c) => c.sourceMessageId === m.id)
                            .map((c) => (
                              <MemoryCandidateCard key={c.id} candidate={c} onDone={() => void refreshCandidates(threadId)} />
                            ))}
                        </div>
                      ) : null}
                    </div>
                    {m.role === "user" ? (
                      <div className="chat-msg-avatar user" aria-hidden>
                        <span className="material-symbols-outlined" style={{ fontSize: "18px" }}>
                          person
                        </span>
                      </div>
                    ) : null}
                  </div>
                ))}
                {busy ? <AiTypingRow assistantLabel={assistantLabel} /> : null}
              </div>
              <div className={`chat-composer ${busy ? "chat-composer--busy" : ""}`}>
                <div className="stitch-composer-inner">
                  <textarea
                    className="chat-input"
                    value={input}
                    onChange={(e) => setInput(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key !== "Enter" || e.shiftKey) return;
                      e.preventDefault();
                      if (canSend && !busy && input.trim()) void onSend();
                    }}
                    placeholder={t("chat.placeholder")}
                    rows={3}
                    disabled={busy}
                  />
                  <p className="auth-muted stitch-composer-hint">{t("chat.composerEnterHint")}</p>
                  <div className="stitch-composer-actions">
                    <button type="button" className="auth-btn sm primary" disabled={!canSend || !input.trim() || busy} onClick={() => void onSend()}>
                      {busy ? (
                        <>
                          <span className="send-btn-spinner" aria-hidden />
                          {t("ui.sending")}
                        </>
                      ) : (
                        t("chat.send")
                      )}
                    </button>
                  </div>
                </div>
                <p className="stitch-privacy-foot">{t("chat.privacyFootnote")}</p>
              </div>
            </>
          ) : null}

          {view === "notes" ? (
            <div className="chat-notes">
              <p className="auth-muted">{t("chat.notesIntro")}</p>
              <textarea className="chat-input" value={noteBody} onChange={(e) => setNoteBody(e.target.value)} rows={4} placeholder={t("chat.notePlaceholder")} />
              <button type="button" className="auth-btn" onClick={() => void saveRawNote()} disabled={!noteBody.trim()}>
                {t("chat.saveNote")}
              </button>
              <ul className="chat-notes-list">
                {rawNotes.map((n) => (
                  <li key={n.id} className="chat-note-item">
                    <p className="chat-note-body">{n.body}</p>
                    <div className="chat-note-actions">
                      <button type="button" className="auth-btn sm" onClick={() => void noteToChat(n.id)}>
                        {t("chat.noteToChat")}
                      </button>
                      <button type="button" className="auth-btn sm secondary" onClick={() => void onDeleteNote(n.id)}>
                        {t("common.delete")}
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}

          {view === "memory" ? <MemoryScreen activeChatThreadId={threadId} /> : null}

          {view === "settings" ? (
            <div className="chat-settings">
              <div className="auth-section">
                <div className="auth-subtitle">{t("ui.appearanceTitle")}</div>
                <p className="auth-muted">{t("ui.appearanceHint")}</p>
                <div className="theme-preset-grid" role="list">
                  {(
                    [
                      ["inner-quiet", "theme-preset-inner-quiet", "ui.themeInnerQuiet"],
                      ["light", "theme-preset-light", "ui.themeLight"],
                      ["midnight", "theme-preset-midnight", "ui.themeMidnight"],
                      ["dawn", "theme-preset-dawn", "ui.themeDawn"],
                    ] as const
                  ).map(([id, swatch, labelKey]) => (
                    <button
                      key={id}
                      type="button"
                      role="listitem"
                      className={`theme-preset-btn ${preset === id ? "active" : ""}`}
                      onClick={() => setPreset(id as ThemePreset)}
                    >
                      <span className={`theme-preset-swatch ${swatch}`} aria-hidden />
                      <span className="theme-preset-name">{t(labelKey)}</span>
                    </button>
                  ))}
                </div>
                <label className="theme-reduced-motion">
                  <input type="checkbox" checked={reducedMotion} onChange={(e) => setReducedMotion(e.target.checked)} />
                  {t("ui.reducedMotion")}
                </label>
              </div>

              <div className="auth-section">
                <div className="auth-subtitle">{t("chat.openrouterKey")}</div>
                <p className="auth-muted">{t("chat.openrouterKeyHint")}</p>
                <p className="auth-muted">{t("chat.keyStoredKeyring")}</p>
                <input
                  type="password"
                  className="auth-input"
                  value={apiKeyDraft}
                  onChange={(e) => setApiKeyDraft(e.target.value)}
                  placeholder={apiConfigured ? "••••••••" : "sk-or-..."}
                />
                <div className="auth-row">
                  <button type="button" className="auth-btn primary" onClick={() => void saveApiKey()}>
                    {t("chat.saveKey")}
                  </button>
                  <button type="button" className="auth-btn secondary" onClick={() => void clearApiKey()}>
                    {t("chat.clearKey")}
                  </button>
                </div>
              </div>

              <div className="auth-section">
                <div className="auth-subtitle">{t("chat.model")}</div>
                <button type="button" className="auth-btn sm" disabled={modelsLoading} onClick={() => void loadModels()}>
                  {modelsLoading ? t("common.loading") : t("chat.reloadModels")}
                </button>
                <select
                  className="lang-select"
                  style={{ display: "block", marginTop: "0.5rem", maxWidth: "100%" }}
                  value={settings?.selectedModelId ?? ""}
                  onChange={(e) => {
                    const v = e.target.value;
                    if (v) void onSelectModel(v);
                  }}
                >
                  <option value="">{t("chat.pickModel")}</option>
                  {models.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name} ({m.id})
                    </option>
                  ))}
                </select>
              </div>

              <div className="auth-section">
                <div className="auth-subtitle">{t("chat.embeddingModel")}</div>
                <p className="auth-muted">{t("chat.embeddingModelHint")}</p>
                <button
                  type="button"
                  className="auth-btn sm"
                  disabled={embeddingModelsLoading}
                  onClick={() => void loadEmbeddingModels()}
                >
                  {embeddingModelsLoading ? t("common.loading") : t("chat.reloadEmbeddingModels")}
                </button>
                <select
                  className="lang-select"
                  style={{ display: "block", marginTop: "0.5rem", maxWidth: "100%" }}
                  value={embeddingSelectValue}
                  onChange={(e) => {
                    const v = e.target.value;
                    if (v === "__manual__") return;
                    setEmbeddingDraft(v);
                  }}
                  aria-label={t("chat.embeddingModel")}
                >
                  <option value="__manual__">{t("chat.embeddingModelManual")}</option>
                  {embeddingModels.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name} ({m.id})
                    </option>
                  ))}
                </select>
                <input
                  className="auth-input"
                  style={{ marginTop: "0.5rem" }}
                  value={embeddingDraft}
                  onChange={(e) => setEmbeddingDraft(e.target.value)}
                  maxLength={160}
                  placeholder="openai/text-embedding-3-small"
                  spellCheck={false}
                  autoComplete="off"
                />
                <button type="button" className="auth-btn sm primary" style={{ marginTop: "0.5rem" }} onClick={() => void saveEmbeddingModel()}>
                  {t("chat.saveEmbeddingModel")}
                </button>
              </div>

              <div className="auth-section">
                <div className="auth-subtitle">{t("chat.tonePreset")}</div>
                <select
                  className="lang-select"
                  value={settings?.tonePreset ?? "warm_support"}
                  onChange={(e) => {
                    void chatApi.settingsSet({ tonePreset: e.target.value }).then(() => refreshSettings());
                  }}
                >
                  <option value="warm_support">{t("chat.toneWarm")}</option>
                  <option value="neutral">{t("chat.toneNeutral")}</option>
                  <option value="coach_brief">{t("chat.toneCoach")}</option>
                </select>
              </div>

              <div className="auth-section">
                <div className="auth-subtitle">{t("chat.assistantDisplayName")}</div>
                <p className="auth-muted">{t("chat.assistantDisplayNameHint")}</p>
                <input
                  className="auth-input"
                  value={assistantDraft}
                  onChange={(e) => setAssistantDraft(e.target.value)}
                  maxLength={48}
                  placeholder={t("chat.roleAssistant")}
                  spellCheck
                />
                <button type="button" className="auth-btn sm primary" style={{ marginTop: "0.5rem" }} onClick={() => void saveAssistantName()}>
                  {t("chat.saveAssistantName")}
                </button>
              </div>

              <div className="auth-section">
                <div className="auth-subtitle">{t("chat.companionHints")}</div>
                <p className="auth-muted">{t("chat.companionHintsHint")}</p>
                <textarea
                  className="auth-input"
                  style={{ minHeight: "5rem", resize: "vertical" }}
                  value={companionDraft}
                  onChange={(e) => setCompanionDraft(e.target.value)}
                  spellCheck
                />
                <button type="button" className="auth-btn sm primary" style={{ marginTop: "0.5rem" }} onClick={() => void saveCompanionHints()}>
                  {t("chat.saveCompanionHints")}
                </button>
              </div>

              <div className="auth-section">
                <div className="auth-subtitle">{t("chat.currency")}</div>
                <select
                  className="lang-select"
                  value={settings?.currency ?? "usd"}
                  onChange={(e) => {
                    void chatApi.settingsSet({ currency: e.target.value }).then(() => refreshSettings());
                  }}
                >
                  <option value="usd">USD</option>
                  <option value="rub">RUB</option>
                </select>
                <label className="auth-label" style={{ marginTop: "0.75rem" }}>
                  {t("chat.usdRubRate")}
                  <input
                    type="number"
                    className="auth-input"
                    min={1}
                    step={0.01}
                    value={settings?.usdRubRate ?? 95}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      if (!Number.isFinite(v) || v <= 0) return;
                      void chatApi.settingsSet({ usdRubRate: v }).then(() => refreshSettings());
                    }}
                  />
                </label>
              </div>

              <div className="auth-section">
                <label className="auth-label">
                  <input
                    type="checkbox"
                    checked={settings?.dialogLogsEnabled ?? true}
                    onChange={(e) => {
                      void chatApi.settingsSet({ dialogLogsEnabled: e.target.checked }).then(() => refreshSettings());
                    }}
                  />{" "}
                  {t("chat.dialogLogs")}
                </label>
                <p className="auth-muted">{t("chat.dialogLogsHint")}</p>
              </div>
            </div>
          ) : null}
        </div>

        {view === "chat" ? (
          <aside className="stitch-rail" aria-label={t("chat.memoryRailTitle")}>
            <div className="stitch-rail-header">
              <h3 className="stitch-rail-title">{t("chat.memoryRailTitle")}</h3>
              <p className="stitch-rail-sub">{t("chat.memoryRailSubtitle")}</p>
            </div>
            <div className="stitch-rail-scroll">
              {candidates.length > 0 ? (
                <>
                  <div className="stitch-rail-card" style={{ fontWeight: 600, fontSize: "0.72rem" }}>
                    {t("chat.pendingFacts")}
                  </div>
                  <ul className="stitch-rail-list">
                    {candidates.slice(0, 5).map((c) => {
                      const s = c.proposedSummary;
                      const short = s.length > 120 ? `${s.slice(0, 120)}…` : s;
                      return <li key={c.id}>{short}</li>;
                    })}
                  </ul>
                </>
              ) : null}
              {!lastSend?.microfactShown && candidates.length === 0 ? <p className="stitch-rail-card-muted">{t("chat.noContextYet")}</p> : null}
            </div>
            <button type="button" className="stitch-rail-link" onClick={() => setView("memory")}>
              {t("chat.openMemory")}
            </button>
            <div className="stitch-rail-foot">{totals ? `Σ ${totals.promptTokens + totals.completionTokens} tok` : ""}</div>
          </aside>
        ) : null}
      </div>
    </div>
  );
}

function MessageDeliveryStatus({ role, state }: { role: string; state: string }) {
  const { t } = useTranslation();
  let icon: string;
  let titleKey: string;
  if (role === "assistant") {
    icon = state === "answered" ? "check" : "schedule";
    titleKey = state === "answered" ? "chat.msgStatusDone" : "chat.msgStatusPending";
  } else {
    switch (state) {
      case "sent":
        icon = "check";
        titleKey = "chat.msgStatusSent";
        break;
      case "queued":
        icon = "schedule";
        titleKey = "chat.msgStatusQueued";
        break;
      case "error":
        icon = "error";
        titleKey = "chat.msgStatusError";
        break;
      case "draft":
        icon = "edit_note";
        titleKey = "chat.msgStatusDraft";
        break;
      default:
        icon = "schedule";
        titleKey = "chat.msgStatusPending";
    }
  }
  const label = t(titleKey);
  return (
    <span className={`msg-delivery msg-delivery--${state}`} title={label} aria-label={label}>
      <span className="material-symbols-outlined msg-delivery-icon" aria-hidden>
        {icon}
      </span>
    </span>
  );
}

function AiTypingRow({ assistantLabel }: { assistantLabel: string }) {
  const { t } = useTranslation();
  return (
    <div className="chat-msg-row assistant chat-typing-row exo-anim-pause" aria-live="polite">
      <div className="chat-msg-avatar assistant" aria-hidden>
        <span className="material-symbols-outlined" style={{ fontSize: "18px" }}>
          smart_toy
        </span>
      </div>
      <div className="chat-msg-block" style={{ maxWidth: "88%" }}>
        <div className="chat-typing-bubble">
          <span className="chat-typing-dot" />
          <span className="chat-typing-dot" />
          <span className="chat-typing-dot" />
        </div>
        <span className="chat-typing-label">
          {assistantLabel} · {t("ui.aiTyping")}
        </span>
      </div>
    </div>
  );
}

function MemoryCandidateCard({
  candidate: c,
  onDone,
}: {
  candidate: MemoryCandidate;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const initDom: MemoryDomainKey =
    c.domain && (MEMORY_DOMAIN_KEYS as readonly string[]).includes(c.domain) ? (c.domain as MemoryDomainKey) : "other";
  const [domain, setDomain] = useState<MemoryDomainKey>(initDom);
  const [summary, setSummary] = useState(c.proposedSummary);
  const [tags, setTags] = useState(c.tags.join(", "));
  const [busy, setBusy] = useState(false);
  const [localErr, setLocalErr] = useState<string | null>(null);

  const save = async () => {
    setBusy(true);
    setLocalErr(null);
    try {
      await memoryApi.candidateAccept(c.id, {
        domain,
        summary,
        tags: tags
          .split(",")
          .map((x) => x.trim())
          .filter(Boolean),
      });
      onDone();
    } catch (e) {
      setLocalErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const reject = async () => {
    setBusy(true);
    setLocalErr(null);
    try {
      await memoryApi.candidateReject(c.id);
      onDone();
    } catch (e) {
      setLocalErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="chat-memory-candidate">
      <div className="chat-memory-candidate-title">{t("memory.candidateTitle")}</div>
      {localErr ? <div className="auth-err chat-banner">{localErr}</div> : null}
      <select className="lang-select" value={domain} onChange={(e) => setDomain(e.target.value as MemoryDomainKey)} disabled={busy}>
        {MEMORY_DOMAIN_KEYS.map((k) => (
          <option key={k} value={k}>
            {t(`memory.domains.${k}`)}
          </option>
        ))}
      </select>
      <textarea className="chat-input" rows={3} value={summary} onChange={(e) => setSummary(e.target.value)} disabled={busy} />
      <input
        className="auth-input"
        value={tags}
        onChange={(e) => setTags(e.target.value)}
        placeholder={t("memory.tagsComma")}
        disabled={busy}
      />
      <div className="chat-memory-candidate-actions">
        <button type="button" className="auth-btn sm primary" disabled={busy} onClick={() => void save()}>
          {t("memory.saveToProfile")}
        </button>
        <button type="button" className="auth-btn sm secondary" disabled={busy} onClick={() => void reject()}>
          {t("memory.dismiss")}
        </button>
      </div>
    </div>
  );
}
