interface ThinkingBubblesProps {
  active: boolean;
  label?: string;
}

export function ThinkingBubbles({ active, label = "Thinking..." }: ThinkingBubblesProps) {
  if (!active) return null;

  return (
    <div
      className="thinking-bubbles-dock"
      role="status"
      aria-live="polite"
      aria-label="Agent thinking"
      data-testid="thinking-bubbles"
    >
      <div className="soap-cluster" aria-hidden="true">
        <span className="soap-sphere soap-sphere-xs" />
        <span className="soap-sphere soap-sphere-sm" />
        <span className="soap-sphere soap-sphere-md" />
        <span className="soap-sphere soap-sphere-lg" />
      </div>
      <span className="thinking-bubbles-label">{label}</span>
    </div>
  );
}
