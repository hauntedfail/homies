import { useEffect, useState } from "react";

interface WorkingIndicatorProps {
  working: boolean;
  blocked?: boolean;
  label?: string | null;
  compact?: boolean;
}

const BRAILLE_FRAMES = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const VERBS = ["Thinking…", "Reading…", "Editing…", "Running…", "Waiting…"];

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function formatElapsed(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  const mins = Math.floor(seconds / 60);
  const rem = seconds % 60;
  return `${mins}m ${String(rem).padStart(2, "0")}s`;
}

export function WorkingIndicator({
  working,
  blocked = false,
  label,
  compact = false,
}: WorkingIndicatorProps) {
  const [frameIdx, setFrameIdx] = useState(0);
  const [verbIdx, setVerbIdx] = useState(0);
  const [elapsed, setElapsed] = useState(0);
  const reducedMotion = prefersReducedMotion();

  useEffect(() => {
    setElapsed(0);
    setFrameIdx(0);
    setVerbIdx(blocked && !working ? 4 : 0);

    const secTimer = window.setInterval(() => {
      setElapsed((s) => s + 1);
    }, 1000);

    if (reducedMotion || (!working && blocked)) {
      return () => {
        window.clearInterval(secTimer);
      };
    }

    const glyphTimer = window.setInterval(() => {
      setFrameIdx((i) => (i + 1) % BRAILLE_FRAMES.length);
    }, 100);

    const verbTimer = window.setInterval(() => {
      setVerbIdx((i) => (i + 1) % VERBS.length);
    }, 2200);

    return () => {
      window.clearInterval(secTimer);
      window.clearInterval(glyphTimer);
      window.clearInterval(verbTimer);
    };
  }, [working, blocked, reducedMotion]);

  const activeVerb =
    blocked && !working
      ? "Waiting…"
      : label && label.trim().length > 0 && label !== "WORKING" && label !== "WAITING"
        ? label
        : reducedMotion
          ? "Working…"
          : VERBS[verbIdx];

  const glyph = reducedMotion
    ? "⠿"
    : blocked && !working
      ? "⏸"
      : BRAILLE_FRAMES[frameIdx];

  return (
    <span
      className={[
        "working-indicator",
        compact ? "compact" : "",
        blocked && !working ? "blocked" : "",
        reducedMotion ? "reduced" : "",
      ]
        .filter(Boolean)
        .join(" ")}
      data-testid="working-indicator"
      role="status"
      aria-live="polite"
    >
      <span className="working-glyph" aria-hidden="true">
        {glyph}
      </span>
      <span className="working-verb">{activeVerb}</span>
      <span className="working-elapsed">{formatElapsed(elapsed)}</span>
    </span>
  );
}
