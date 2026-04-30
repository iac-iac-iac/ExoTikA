import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { MEMORY_DOMAIN_KEYS, memoryApi, type MemoryDomainKey, type MemoryFact, type MemoryEvent, type PalaceDrawer, type PalaceRoom, type PalaceWing } from "./api";
import { MemoryGraph } from "./MemoryGraph";
import { open } from "@tauri-apps/plugin-dialog";

type MemoryLayout = "list" | "graph";
type MemoryMode = "facts" | "palace";

/** Virtual room id: list newest drawers from all rooms. */
export const PALACE_ROOM_ALL_RECENT = 0;

export type MemoryScreenProps = {
  /** Current chat thread; Palace auto-selects matching `memory_room` when set. */
  activeChatThreadId?: number | null;
};

export function MemoryScreen({ activeChatThreadId = null }: MemoryScreenProps) {
  const { t } = useTranslation();
  const [layout, setLayout] = useState<MemoryLayout>("list");
  const [tab, setTab] = useState<MemoryDomainKey>("emotions_psyche");
  const [facts, setFacts] = useState<MemoryFact[]>([]);
  const [events, setEvents] = useState<MemoryEvent[]>([]);
  const [searchQ, setSearchQ] = useState("");
  const [tagQ, setTagQ] = useState("");
  const [includeForgotten, setIncludeForgotten] = useState(false);
  const [selected, setSelected] = useState<MemoryFact | null>(null);
  const [editSummary, setEditSummary] = useState("");
  const [editDomain, setEditDomain] = useState<MemoryDomainKey>("other");
  const [editTags, setEditTags] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [showEvents, setShowEvents] = useState(false);
  const [mode, setMode] = useState<MemoryMode>("facts");
  const [palaceWings, setPalaceWings] = useState<PalaceWing[]>([]);
  const [palaceRooms, setPalaceRooms] = useState<PalaceRoom[]>([]);
  const [palaceDrawers, setPalaceDrawers] = useState<PalaceDrawer[]>([]);
  const [palaceWingId, setPalaceWingId] = useState<number>(1);
  const [palaceRoomId, setPalaceRoomId] = useState<number>(PALACE_ROOM_ALL_RECENT);
  const [newWingName, setNewWingName] = useState("");
  const [newRoomName, setNewRoomName] = useState("");
  const [palaceQ, setPalaceQ] = useState("");
  const [palaceSel, setPalaceSel] = useState<PalaceDrawer | null>(null);

  const refreshFacts = useCallback(async () => {
    setErr(null);
    try {
      const q = searchQ.trim();
      const tg = tagQ.trim();
      if (q || tg) {
        const hits = await memoryApi.search(q || null, tg || null, 80);
        const full: MemoryFact[] = [];
        for (const h of hits) {
          try {
            full.push(await memoryApi.factGet(h.id));
          } catch {
            /* skip */
          }
        }
        setFacts(full);
        return;
      }
      if (layout === "graph") {
        const list = await memoryApi.factsList(null, includeForgotten);
        setFacts(list);
        return;
      }
      const list = await memoryApi.factsList(tab, includeForgotten);
      setFacts(list);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  }, [tab, searchQ, tagQ, includeForgotten, layout, mode]);

  const refreshPalaceWings = useCallback(async () => {
    try {
      const w = await memoryApi.palaceWingsList();
      setPalaceWings(w);
    } catch {
      /* ignore */
    }
  }, []);

  const refreshPalaceRooms = useCallback(
    async (wingId: number) => {
      try {
        const r = await memoryApi.palaceRoomsList(wingId);
        setPalaceRooms(r);
        setPalaceRoomId((prev) => {
          if (activeChatThreadId != null) {
            const match = r.find((x) => x.threadId === activeChatThreadId);
            if (match) return match.id;
          }
          if (prev === PALACE_ROOM_ALL_RECENT) return PALACE_ROOM_ALL_RECENT;
          if (r.some((x) => x.id === prev)) return prev;
          return r[0]?.id ?? PALACE_ROOM_ALL_RECENT;
        });
      } catch {
        /* ignore */
      }
    },
    [activeChatThreadId],
  );

  const refreshPalaceDrawers = useCallback(async (roomId: number) => {
    try {
      if (roomId === PALACE_ROOM_ALL_RECENT) {
        setPalaceDrawers(await memoryApi.palaceDrawersRecent(150));
      } else {
        setPalaceDrawers(await memoryApi.palaceDrawersList(roomId, 150));
      }
    } catch {
      /* ignore */
    }
  }, []);

  useEffect(() => {
    if (mode !== "palace") return;
    void refreshPalaceWings();
  }, [mode, refreshPalaceWings]);

  useEffect(() => {
    if (mode !== "palace") return;
    void refreshPalaceRooms(palaceWingId);
  }, [mode, palaceWingId, activeChatThreadId, refreshPalaceRooms]);

  useEffect(() => {
    if (mode !== "palace") return;
    void refreshPalaceDrawers(palaceRoomId);
  }, [mode, palaceRoomId, refreshPalaceDrawers]);

  const refreshEvents = useCallback(async () => {
    try {
      setEvents(await memoryApi.eventsList(120));
    } catch {
      /* ignore */
    }
  }, []);

  useEffect(() => {
    void refreshFacts();
  }, [refreshFacts]);

  useEffect(() => {
    if (showEvents) void refreshEvents();
  }, [showEvents, refreshEvents]);

  useEffect(() => {
    if (!selected) {
      setEditSummary("");
      setEditDomain("other");
      setEditTags("");
      return;
    }
    setEditSummary(selected.summary);
    setEditDomain(selected.domain as MemoryDomainKey);
    setEditTags(selected.tags.join(", "));
  }, [selected]);

  const domainLabel = useMemo(() => (k: MemoryDomainKey) => t(`memory.domains.${k}`), [t]);

  const onSaveFact = async () => {
    if (selected == null) return;
    setErr(null);
    try {
      const tags = editTags
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      await memoryApi.factUpdate(selected.id, editSummary, editDomain, tags);
      await refreshFacts();
      await refreshEvents();
      const upd = await memoryApi.factGet(selected.id);
      setSelected(upd);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onForget = async () => {
    if (selected == null) return;
    setErr(null);
    try {
      await memoryApi.factForget(selected.id);
      setSelected(null);
      await refreshFacts();
      await refreshEvents();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onRestore = async () => {
    if (selected == null) return;
    setErr(null);
    try {
      await memoryApi.factRestore(selected.id);
      await refreshFacts();
      await refreshEvents();
      setSelected(await memoryApi.factGet(selected.id));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onPalaceSearch = async () => {
    setErr(null);
    try {
      const q = palaceQ.trim();
      if (!q) {
        await refreshPalaceDrawers(palaceRoomId);
        return;
      }
      setPalaceDrawers(await memoryApi.palaceDrawersSearch(q, 60));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onPalaceImport = async () => {
    setErr(null);
    try {
      const picked = await open({
        multiple: false,
        title: t("memory.palacePickFile"),
        filters: [{ name: "Text / Markdown", extensions: ["txt", "md", "markdown"] }],
      });
      if (picked == null || typeof picked !== "string") return;
      await memoryApi.palaceIngestFile(palaceWingId, palaceRoomId, picked);
      await refreshPalaceDrawers(palaceRoomId);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onPalaceAddWing = async () => {
    const n = newWingName.trim();
    if (!n) return;
    setErr(null);
    try {
      const id = await memoryApi.palaceWingCreate(n);
      await refreshPalaceWings();
      setPalaceWingId(id);
      setNewWingName("");
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const onPalaceAddRoom = async () => {
    const n = newRoomName.trim();
    if (!n) return;
    setErr(null);
    try {
      const id = await memoryApi.palaceRoomCreate(palaceWingId, n);
      await refreshPalaceRooms(palaceWingId);
      setPalaceRoomId(id);
      setNewRoomName("");
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const renderFactButton = (f: MemoryFact) => (
    <button
      type="button"
      className={selected?.id === f.id ? "memory-fact-row active" : "memory-fact-row"}
      onClick={() => setSelected(f)}
    >
      <span className="memory-fact-dom">{domainLabel(f.domain as MemoryDomainKey)}</span>
      <span className="memory-fact-sum">{f.summary}</span>
      {f.forgottenAt ? <span className="memory-forgot-badge">×</span> : null}
    </button>
  );

  return (
    <div className="memory-panel">
      <div className="memory-layout-toggle">
        <button
          type="button"
          className={`memory-layout-btn ${mode === "facts" ? "active" : ""}`}
          onClick={() => setMode("facts")}
        >
          {t("memory.modeFacts")}
        </button>
        <button
          type="button"
          className={`memory-layout-btn ${mode === "palace" ? "active" : ""}`}
          onClick={() => setMode("palace")}
        >
          {t("memory.modePalace")}
        </button>
      </div>

      {err ? <div className="auth-err chat-banner">{err}</div> : null}

      {mode === "palace" ? (
        <>
          <p className="auth-muted memory-palace-intro">{t("memory.palaceIntro")}</p>
          <div className="memory-palace-toolbar">
            <select
              className="lang-select"
              value={palaceWingId}
              aria-label={t("memory.palaceWing")}
              onChange={(e) => setPalaceWingId(Number(e.target.value))}
            >
              {palaceWings.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.name}
                </option>
              ))}
            </select>
            <input
              className="auth-input memory-search"
              style={{ maxWidth: "10rem" }}
              value={newWingName}
              onChange={(e) => setNewWingName(e.target.value)}
              placeholder={t("memory.palaceNewWingPlaceholder")}
              maxLength={120}
            />
            <button type="button" className="auth-btn sm secondary" onClick={() => void onPalaceAddWing()}>
              {t("memory.palaceAddWing")}
            </button>
            <select
              className="lang-select"
              value={palaceRoomId}
              aria-label={t("memory.palaceRoom")}
              onChange={(e) => setPalaceRoomId(Number(e.target.value))}
            >
              <option value={PALACE_ROOM_ALL_RECENT}>{t("memory.palaceAllRecent")}</option>
              {palaceRooms.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.threadId != null ? `${r.name} (#${r.threadId})` : r.name}
                </option>
              ))}
            </select>
            <input
              className="auth-input memory-search"
              style={{ maxWidth: "10rem" }}
              value={newRoomName}
              onChange={(e) => setNewRoomName(e.target.value)}
              placeholder={t("memory.palaceNewRoomPlaceholder")}
              maxLength={120}
            />
            <button type="button" className="auth-btn sm secondary" onClick={() => void onPalaceAddRoom()}>
              {t("memory.palaceAddRoom")}
            </button>
            <input
              className="auth-input memory-search"
              value={palaceQ}
              onChange={(e) => setPalaceQ(e.target.value)}
              placeholder={t("memory.palaceSearch")}
            />
            <button type="button" className="auth-btn sm" onClick={() => void onPalaceSearch()}>
              {t("memory.palaceSearchBtn")}
            </button>
            <button type="button" className="auth-btn sm secondary" onClick={() => void refreshPalaceDrawers(palaceRoomId)}>
              {t("memory.refresh")}
            </button>
            <button
              type="button"
              className="auth-btn sm secondary"
              disabled={palaceRoomId === PALACE_ROOM_ALL_RECENT}
              title={palaceRoomId === PALACE_ROOM_ALL_RECENT ? t("memory.palaceImportNeedsRoom") : undefined}
              onClick={() => void onPalaceImport()}
            >
              {t("memory.palaceImportFile")}
            </button>
          </div>
          <div className="memory-split">
            <div className="memory-fact-list-wrap">
              <ul className="memory-fact-list">
                {palaceDrawers.length === 0 ? <p className="auth-muted">{t("memory.palaceEmpty")}</p> : null}
                {palaceDrawers.map((d) => (
                  <li key={d.id}>
                    <button
                      type="button"
                      className={palaceSel?.id === d.id ? "memory-fact-row active" : "memory-fact-row"}
                      onClick={() => setPalaceSel(d)}
                    >
                      <span className="memory-fact-dom">
                        {d.wingName} / {d.roomName}
                      </span>
                      <span className="memory-fact-sum">
                        {d.sourceType} · {d.body.length > 100 ? `${d.body.slice(0, 98)}…` : d.body}
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            </div>
            <div className="memory-detail">
              {palaceSel ? (
                <pre className="memory-palace-body">{palaceSel.body}</pre>
              ) : (
                <p className="auth-muted">{t("memory.palaceSelect")}</p>
              )}
            </div>
          </div>
        </>
      ) : (
        <>
      <div className="memory-layout-toggle">
        <button
          type="button"
          className={`memory-layout-btn ${layout === "list" ? "active" : ""}`}
          onClick={() => setLayout("list")}
        >
          {t("memory.viewList")}
        </button>
        <button
          type="button"
          className={`memory-layout-btn ${layout === "graph" ? "active" : ""}`}
          onClick={() => setLayout("graph")}
        >
          {t("memory.viewGraph")}
        </button>
      </div>
      {layout === "graph" ? <p className="auth-muted memory-graph-hint">{t("memory.graphHint")}</p> : null}

      {layout === "list" ? (
        <div className="memory-domain-tabs">
          {MEMORY_DOMAIN_KEYS.map((k) => (
            <button
              key={k}
              type="button"
              className={k === tab && !searchQ.trim() && !tagQ.trim() ? "memory-tab active" : "memory-tab"}
              onClick={() => {
                setTab(k);
                setSearchQ("");
                setTagQ("");
              }}
            >
              {domainLabel(k)}
            </button>
          ))}
        </div>
      ) : null}

      <div className="memory-toolbar">
        <input
          className="auth-input memory-search"
          value={searchQ}
          onChange={(e) => setSearchQ(e.target.value)}
          placeholder={t("memory.search")}
        />
        <input
          className="auth-input memory-search"
          value={tagQ}
          onChange={(e) => setTagQ(e.target.value)}
          placeholder={t("memory.tagFilter")}
        />
        <label className="memory-check">
          <input type="checkbox" checked={includeForgotten} onChange={(e) => setIncludeForgotten(e.target.checked)} />
          {t("memory.includeForgotten")}
        </label>
        <button type="button" className="auth-btn sm" onClick={() => void refreshFacts()}>
          {t("memory.refresh")}
        </button>
        <button type="button" className="auth-btn sm secondary" onClick={() => setShowEvents((x) => !x)}>
          {t("memory.timeline")}
        </button>
      </div>

      {showEvents ? (
        <ul className="memory-events">
          {events.map((ev) => (
            <li key={ev.id}>
              <span className="auth-muted">{ev.createdAt}</span> · {ev.entityType} #{ev.entityId} · {ev.action}
            </li>
          ))}
        </ul>
      ) : null}

      <div className="memory-split">
        <div className="memory-fact-list-wrap">
          {layout === "graph" ? (
            <div className="memory-graph-pane" aria-label={t("memory.viewGraph")}>
              <MemoryGraph facts={facts} selectedId={selected?.id ?? null} onSelect={setSelected} />
            </div>
          ) : (
            <ul className="memory-fact-list">
              {facts.length === 0 ? <p className="auth-muted">{t("memory.noFacts")}</p> : null}
              {facts.map((f) => (
                <li key={f.id}>{renderFactButton(f)}</li>
              ))}
            </ul>
          )}
        </div>

        <div className="memory-detail">
          {selected ? (
            <>
              <label className="auth-label">
                {t("memory.domain")}
                <select className="lang-select" value={editDomain} onChange={(e) => setEditDomain(e.target.value as MemoryDomainKey)}>
                  {MEMORY_DOMAIN_KEYS.map((k) => (
                    <option key={k} value={k}>
                      {domainLabel(k)}
                    </option>
                  ))}
                </select>
              </label>
              <label className="auth-label">
                {t("memory.summaryEdit")}
                <textarea className="chat-input" rows={4} value={editSummary} onChange={(e) => setEditSummary(e.target.value)} />
              </label>
              <label className="auth-label">
                {t("memory.tagsComma")}
                <input className="auth-input" value={editTags} onChange={(e) => setEditTags(e.target.value)} />
              </label>
              <div className="memory-detail-actions">
                <button type="button" className="auth-btn primary" onClick={() => void onSaveFact()}>
                  {t("memory.save")}
                </button>
                <button type="button" className="auth-btn secondary" onClick={() => void onForget()}>
                  {t("memory.forget")}
                </button>
                {selected.forgottenAt ? (
                  <button type="button" className="auth-btn sm" onClick={() => void onRestore()}>
                    {t("memory.restore")}
                  </button>
                ) : null}
              </div>
            </>
          ) : (
            <p className="auth-muted">{facts.length === 0 ? t("memory.noFacts") : t("memory.selectFact")}</p>
          )}
        </div>
      </div>
        </>
      )}
    </div>
  );
}
