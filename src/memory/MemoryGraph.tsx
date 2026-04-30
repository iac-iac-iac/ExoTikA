import { useMemo } from "react";
import { useTranslation } from "react-i18next";

import type { MemoryFact } from "./api";

const VIEW_W = 560;
const VIEW_H = 380;
const MAX_NODES = 90;

function factsLinked(a: MemoryFact, b: MemoryFact): boolean {
  if (a.id === b.id) return false;
  if (a.domain === b.domain) return true;
  const lower = new Set(a.tags.map((t) => t.toLowerCase()));
  for (const t of b.tags) {
    if (lower.has(t.toLowerCase())) return true;
  }
  return false;
}

function runLayout(n: number, edges: [number, number][], w: number, h: number): { x: number; y: number }[] {
  const pts = Array.from({ length: n }, (_, i) => {
    const ang = (2 * Math.PI * i) / Math.max(n, 1);
    return {
      x: w / 2 + Math.cos(ang) * (w * 0.32),
      y: h / 2 + Math.sin(ang) * (h * 0.3),
      vx: 0,
      vy: 0,
    };
  });
  const kRep = 900;
  const kAttr = 0.022;
  const damping = 0.5;
  for (let iter = 0; iter < 55; iter++) {
    const fx = new Array(n).fill(0);
    const fy = new Array(n).fill(0);
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        const dx = pts[i].x - pts[j].x;
        const dy = pts[i].y - pts[j].y;
        const d2 = dx * dx + dy * dy + 6;
        const f = kRep / d2;
        const d = Math.sqrt(d2);
        fx[i] += (dx / d) * f;
        fy[i] += (dy / d) * f;
        fx[j] -= (dx / d) * f;
        fy[j] -= (dy / d) * f;
      }
    }
    for (const [i, j] of edges) {
      const dx = pts[j].x - pts[i].x;
      const dy = pts[j].y - pts[i].y;
      const dist = Math.sqrt(dx * dx + dy * dy) || 0.01;
      const target = 68;
      const f = kAttr * (dist - target);
      fx[i] += (dx / dist) * f;
      fy[i] += (dy / dist) * f;
      fx[j] -= (dx / dist) * f;
      fy[j] -= (dy / dist) * f;
    }
    for (let i = 0; i < n; i++) {
      fx[i] -= kAttr * 0.2 * (pts[i].x - w / 2);
      fy[i] -= kAttr * 0.2 * (pts[i].y - h / 2);
    }
    for (let i = 0; i < n; i++) {
      pts[i].vx = (pts[i].vx + fx[i]) * damping;
      pts[i].vy = (pts[i].vy + fy[i]) * damping;
      pts[i].x += pts[i].vx;
      pts[i].y += pts[i].vy;
      pts[i].x = Math.max(28, Math.min(w - 28, pts[i].x));
      pts[i].y = Math.max(28, Math.min(h - 28, pts[i].y));
    }
  }
  return pts.map((p) => ({ x: p.x, y: p.y }));
}

export function MemoryGraph({
  facts,
  selectedId,
  onSelect,
}: {
  facts: MemoryFact[];
  selectedId: number | null;
  onSelect: (f: MemoryFact) => void;
}) {
  const { t } = useTranslation();
  const { nodes, positions, edgeList, capped } = useMemo(() => {
    const slice = facts.length > MAX_NODES ? facts.slice(0, MAX_NODES) : facts;
    const n = slice.length;
    const edges: [number, number][] = [];
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        if (factsLinked(slice[i], slice[j])) edges.push([i, j]);
      }
    }
    const pos = runLayout(n, edges, VIEW_W, VIEW_H);
    return { nodes: slice, positions: pos, edgeList: edges, capped: facts.length > MAX_NODES };
  }, [facts]);

  if (nodes.length === 0) {
    return <p className="auth-muted">{t("memory.noFacts")}</p>;
  }

  return (
    <div className="memory-graph-wrap">
      {capped ? (
        <p className="auth-muted memory-graph-cap">{t("memory.graphNodeCap", { count: MAX_NODES })}</p>
      ) : null}
      <svg
        className="memory-graph-svg"
        viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
        preserveAspectRatio="xMidYMid meet"
        role="img"
        aria-label={t("memory.viewGraph")}
      >
        {edgeList.map(([i, j], ei) => (
          <line
            key={`e-${ei}`}
            x1={positions[i].x}
            y1={positions[i].y}
            x2={positions[j].x}
            y2={positions[j].y}
            className="memory-graph-edge"
          />
        ))}
        {nodes.map((f, i) => {
          const short =
            f.summary.length > 42 ? `${f.summary.slice(0, 40)}…` : f.summary;
          const active = selectedId === f.id;
          return (
            <g
              key={f.id}
              className="memory-graph-node-group"
              onClick={() => onSelect(f)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onSelect(f);
                }
              }}
              role="button"
              tabIndex={0}
            >
              <title>{f.summary}</title>
              <circle
                cx={positions[i].x}
                cy={positions[i].y}
                r={active ? 24 : 19}
                className={`memory-graph-node ${active ? "active" : ""} ${f.forgottenAt ? "forgotten" : ""}`}
              />
              <text
                x={positions[i].x}
                y={positions[i].y + 36}
                textAnchor="middle"
                className="memory-graph-label"
                pointerEvents="none"
              >
                {short}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}
