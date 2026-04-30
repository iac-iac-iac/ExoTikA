import { ipcInvoke } from "../auth/api";

export const MEMORY_DOMAIN_KEYS = [
  "emotions_psyche",
  "health_body",
  "relations_social",
  "work_study",
  "values_goals_meaning",
  "triggers_stress_coping",
  "life_routine_misc",
  "other",
  "hobbies_sports",
  "finance_money",
  "education_learning",
  "home_housing",
] as const;

export type MemoryDomainKey = (typeof MEMORY_DOMAIN_KEYS)[number];

export interface MemoryFact {
  id: number;
  domain: string;
  summary: string;
  validFrom: string | null;
  validTo: string | null;
  sourceMessageId: number | null;
  forgottenAt: string | null;
  createdAt: string;
  updatedAt: string;
  tags: string[];
}

export interface MemoryCandidate {
  id: number;
  proposedSummary: string;
  domain: string | null;
  sourceMessageId: number | null;
  status: string;
  createdAt: string;
  detailJson: string | null;
  tags: string[];
}

export interface MemorySearchHit {
  id: number;
  domain: string;
  summary: string;
}

export interface MemoryEvent {
  id: number;
  entityType: string;
  entityId: number;
  action: string;
  detailJson: string | null;
  createdAt: string;
}

export interface MemoryTag {
  id: number;
  name: string;
}

export interface PalaceWing {
  id: number;
  name: string;
  slug: string;
  sortOrder: number;
}

export interface PalaceRoom {
  id: number;
  wingId: number;
  threadId: number | null;
  name: string;
  sortOrder: number;
}

export interface PalaceDrawer {
  id: number;
  roomId: number;
  sourceType: string;
  threadId: number | null;
  wingName: string;
  roomName: string;
  body: string;
  createdAt: string;
}

export interface MemoryAcceptPatch {
  domain: string;
  summary?: string | null;
  tags?: string[];
}

export const memoryApi = {
  factsList: (domain: string | null, includeForgotten?: boolean) =>
    ipcInvoke<MemoryFact[]>("memory_facts_list", { domain, includeForgotten }),

  factGet: (id: number) => ipcInvoke<MemoryFact>("memory_fact_get", { id }),

  factUpdate: (id: number, summary: string, domain: string, tags: string[]) =>
    ipcInvoke<void>("memory_fact_update", { id, summary, domain, tags }),

  factForget: (id: number) => ipcInvoke<void>("memory_fact_forget", { id }),

  factRestore: (id: number) => ipcInvoke<void>("memory_fact_restore", { id }),

  search: (q: string | null, tag: string | null, limit?: number) =>
    ipcInvoke<MemorySearchHit[]>("memory_search", { q, tag, limit }),

  tagsList: () => ipcInvoke<MemoryTag[]>("memory_tags_list"),

  candidatesPending: (threadId: number) =>
    ipcInvoke<MemoryCandidate[]>("memory_candidates_pending_for_thread", { threadId }),

  candidateReject: (id: number) => ipcInvoke<void>("memory_candidate_reject", { id }),

  candidateAccept: (id: number, patch: MemoryAcceptPatch) =>
    ipcInvoke<number>("memory_candidate_accept", { id, patch }),

  eventsList: (limit?: number) => ipcInvoke<MemoryEvent[]>("memory_events_list", { limit }),

  suggestFromAssistant: (assistantMessageId: number) =>
    ipcInvoke<number>("memory_suggest_from_assistant_message", { assistantMessageId }),

  palaceWingsList: () => ipcInvoke<PalaceWing[]>("palace_wings_list"),

  palaceWingCreate: (name: string) => ipcInvoke<number>("palace_wing_create", { name }),

  palaceRoomsList: (wingId: number) => ipcInvoke<PalaceRoom[]>("palace_rooms_list", { wingId }),

  palaceRoomCreate: (wingId: number, name: string) =>
    ipcInvoke<number>("palace_room_create", { wingId, name }),

  palaceDrawersList: (roomId: number, limit?: number) =>
    ipcInvoke<PalaceDrawer[]>("palace_drawers_list", { roomId, limit }),

  palaceDrawersRecent: (limit?: number) => ipcInvoke<PalaceDrawer[]>("palace_drawers_recent", { limit }),

  palaceDrawersSearch: (q: string, limit?: number) =>
    ipcInvoke<PalaceDrawer[]>("palace_drawers_search", { q, limit }),

  palaceIngestFile: (wingId: number, roomId: number, path: string) =>
    ipcInvoke<number>("palace_ingest_file", {
      req: { wingId, roomId, path },
    }),
};
