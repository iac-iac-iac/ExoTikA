import { ipcInvoke } from "../auth/api";

export interface LlmKeyStatus {
  configured: boolean;
}

export interface ChatSettings {
  selectedModelId: string | null;
  promptUsdPerMillion: number | null;
  completionUsdPerMillion: number | null;
  currency: string;
  usdRubRate: number;
  dialogLogsEnabled: boolean;
  tonePreset: string;
  companionInstructions: string | null;
  assistantDisplayName: string | null;
  /** OpenRouter model id used for memory / Palace embeddings (semantic search). */
  embeddingModelId: string;
}

export interface ChatSettingsPatch {
  selectedModelId?: string | null;
  promptUsdPerMillion?: number | null;
  completionUsdPerMillion?: number | null;
  currency?: string;
  usdRubRate?: number;
  dialogLogsEnabled?: boolean;
  tonePreset?: string;
  companionInstructions?: string | null;
  assistantDisplayName?: string | null;
  embeddingModelId?: string | null;
}

export interface OrModel {
  id: string;
  name: string;
  promptUsdPerMillion: number | null;
  completionUsdPerMillion: number | null;
}

export interface ChatThread {
  id: number;
  title: string | null;
  updatedAt: string;
}

export interface ChatMessage {
  id: number;
  threadId: number;
  role: string;
  body: string;
  state: string;
  createdAt: string;
  metaJson: string | null;
}

export interface SendResult {
  userMessageId: number;
  assistantMessageId: number;
  promptTokens: number;
  completionTokens: number;
  costUsd: number | null;
  costRub: number | null;
  microfactShown: string | null;
}

export interface UsageTotals {
  promptTokens: number;
  completionTokens: number;
  costUsd: number | null;
}

export interface RawNote {
  id: number;
  body: string;
  createdAt: string;
}

export const chatApi = {
  openrouterStatus: () => ipcInvoke<LlmKeyStatus>("llm_openrouter_status"),
  openrouterSetKey: (key: string) => ipcInvoke<void>("llm_openrouter_set_key", { key }),
  openrouterClearKey: () => ipcInvoke<void>("llm_openrouter_clear_key"),
  modelsList: () => ipcInvoke<OrModel[]>("llm_models_list"),
  embeddingModelsList: () => ipcInvoke<OrModel[]>("llm_embedding_models_list"),
  settingsGet: () => ipcInvoke<ChatSettings>("chat_settings_get"),
  settingsSet: (patch: ChatSettingsPatch) => ipcInvoke<void>("chat_settings_set", { patch }),
  threadsList: () => ipcInvoke<ChatThread[]>("chat_threads_list"),
  threadCreate: (title: string | null) => ipcInvoke<number>("chat_thread_create", { title }),
  messagesList: (threadId: number) => ipcInvoke<ChatMessage[]>("chat_messages_list", { threadId }),
  send: (threadId: number, body: string) => ipcInvoke<SendResult>("chat_send", { threadId, body }),
  retryMessage: (messageId: number) => ipcInvoke<SendResult>("chat_retry_message", { messageId }),
  submitDraft: (messageId: number) => ipcInvoke<SendResult>("chat_submit_draft", { messageId }),
  threadDelete: (threadId: number) => ipcInvoke<void>("chat_thread_delete", { threadId }),
  draftDelete: (messageId: number) => ipcInvoke<void>("chat_draft_delete", { messageId }),
  usageTotals: () => ipcInvoke<UsageTotals>("chat_usage_totals"),
  rawNotesList: () => ipcInvoke<RawNote[]>("raw_notes_list"),
  rawNoteCreate: (body: string) => ipcInvoke<number>("raw_note_create", { body }),
  rawNoteSendToChat: (noteId: number, threadId: number) =>
    ipcInvoke<number>("raw_note_send_to_chat", { noteId, threadId }),
  rawNoteDelete: (noteId: number) => ipcInvoke<void>("raw_note_delete", { noteId }),
};
