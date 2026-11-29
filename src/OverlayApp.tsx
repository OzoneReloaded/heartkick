/// Native always-on-top mini overlay. Two layouts:
///  - compact:  heart + BPM
///  - expanded: heart + BPM, min/avg/max, and a sparkline of the last minute
/// Everything scales with the window via container query units, so resizing the
/// window resizes the content. Drag anywhere to move; right-click for the menu.

import { useEngine } from "./hooks/useEngine";
import { useOverlayPrefs } from "./hooks/useOverlayPrefs";
import { api } from "./api";
import type { HrSample } from "./types";

const HEART =
  "M50 85 C50 85 10 55 10 30 C10 16 21 8 30 8 C38 8 45 13 50 20 C55 13 62 8 70 8 C79 8 90 16 90 30 C90 55 50 85 50 85Z";
const WINDOW_MS = 60_000;

function Sparkline({ samples }: { samples: HrSample[] }) {
  const last = samples.length ? Date.parse(samples[samples.length - 1].timestamp) : 0;
  const pts = samples
    .map((s) => ({ t: Date.parse(s.timestamp), bpm: s.bpm }))
    .filter((p) => last - p.t <= WINDOW_MS && p.bpm > 0);
  if (pts.length < 2) return <div style={{ flex: 1 }} />;
  const lo = Math.min(...pts.map((p) => p.bpm)) - 3;
  const hi = Math.max(...pts.map((p) => p.bpm)) + 3;
  const x = (t: number) => ((t - (last - WINDOW_MS)) / WINDOW_MS) * 100;
  const y = (b: number) => 100 - ((b - lo) / (hi - lo)) * 100;
  const line = pts.map((p) => `${x(p.t).toFixed(2)},${y(p.bpm).toFixed(2)}`).join(" ");
  return (
    <svg
      viewBox="0 0 100 100"
      preserveAspectRatio="none"
      style={{ flex: 1, minHeight: 0, width: "100%" }}
    >
      <polyline
        points={line}
        fill="none"
        stroke="var(--color-pulse)"
        stroke-width="2"
        stroke-linejoin="round"
        stroke-linecap="round"
        vector-effect="non-scaling-stroke"
      />
    </svg>
  );
}

function Stat({ label, value }: { label: string; value: number | null | undefined }) {
  return (
    <div style={{ textAlign: "center", lineHeight: 1.1 }}>
      <div style={{ fontSize: "min(9cqh, 4cqw)", opacity: 0.5, textTransform: "uppercase" }}>
        {label}
      </div>
      <div style={{ fontSize: "min(15cqh, 7cqw)", fontWeight: 600 }}>
        {value != null ? Math.round(value) : "–"}
      </div>
    </div>
  );
}

export function OverlayApp() {
  const { snapshot, recent } = useEngine();
  const prefs = useOverlayPrefs();
  const expanded = prefs?.mode === "expanded";

  const bpm = snapshot?.last_sample?.bpm ?? 0;
  const live = snapshot?.state === "connected" && bpm > 0;
  const pulseKey = snapshot?.last_sample?.timestamp ?? "idle";
  const s = snapshot?.session;

  return (
    <div
      onMouseDown={(e) => {
        if (e.button === 0) api.overlayStartDrag().catch(() => {});
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        api.overlayContextMenu().catch(() => {});
      }}
      style={{
        height: "100vh",
        width: "100vw",
        boxSizing: "border-box",
        containerType: "size",
        display: "flex",
        flexDirection: "column",
        gap: "3cqh",
        padding: "6cqh 6cqw",
        borderRadius: "14px",
        background: "rgba(10,10,15,0.78)",
        border: "1px solid rgba(255,255,255,0.1)",
        color: "#f2f2f5",
        userSelect: "none",
        cursor: "default",
        overflow: "hidden",
        fontFamily: "ui-sans-serif, system-ui, 'Segoe UI', sans-serif",
      }}
    >
      <div
        style={{
          flex: expanded ? "0 0 42%" : 1,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          gap: "6cqw",
          minHeight: 0,
        }}
      >
        <svg
          key={pulseKey}
          class="heartkick-pulse"
          viewBox="0 0 100 100"
          style={{
            height: expanded ? "100%" : "min(80cqh, 36cqw)",
            width: expanded ? "auto" : "min(80cqh, 36cqw)",
            maxHeight: "100%",
            flexShrink: 0,
            fill: "var(--color-pulse)",
            opacity: live ? 1 : 0.3,
            ["--pulse-duration" as string]: "0.35s",
          }}
        >
          <path d={HEART} />
        </svg>
        <span
          style={{
            fontSize: expanded ? "min(38cqh, 24cqw)" : "min(66cqh, 30cqw)",
            fontWeight: 700,
            fontVariantNumeric: "tabular-nums",
            lineHeight: 1,
            opacity: live ? 1 : 0.4,
          }}
        >
          {live ? Math.round(bpm) : "--"}
        </span>
      </div>

      {expanded && (
        <>
          <div style={{ display: "flex", justifyContent: "space-around" }}>
            <Stat label="min" value={s?.min_bpm} />
            <Stat label="avg" value={s?.avg_bpm} />
            <Stat label="max" value={s?.max_bpm} />
          </div>
          <Sparkline samples={recent} />
        </>
      )}
    </div>
  );
}
