import { useEffect, useState } from "react";
import { resolveThinkingPhrase } from "../utils/thinkingPhrases";

interface ThinkingBubblesProps {
  active: boolean;
  label?: string;
}

const BUBBLES = [0, 1, 2, 3] as const;

export function ThinkingBubbles({ active, label }: ThinkingBubblesProps) {
  const [tick, setTick] = useState(0);

  useEffect(() => {
    if (!active) return;
    setTick(0);
    const timer = window.setInterval(() => setTick((value) => value + 1), 2400);
    return () => window.clearInterval(timer);
  }, [active]);

  if (!active) return null;

  const phrase = resolveThinkingPhrase(label, tick);

  return (
    <div
      className="thinking-bubbles-dock"
      role="status"
      aria-live="polite"
      aria-label={phrase}
      data-testid="thinking-bubbles"
    >
      <div className="thinking-bubble-track" aria-hidden="true">
        {BUBBLES.map((index) => (
          <span key={index} className="thinking-bubble" />
        ))}
      </div>
      <span className="thinking-bubbles-label">{phrase}</span>
    </div>
  );
}
