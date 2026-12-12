interface MentionCandidate {
  handle: string;
  label: string;
  gateway: string;
}

interface SlashCandidate {
  cmd: string;
  desc: string;
}

interface ComposerSuggestionPopoverProps {
  mentionCandidates: MentionCandidate[];
  slashCandidates: SlashCandidate[];
  activeSuggestion: number;
  onHoverIndex: (idx: number) => void;
  onPickMention: (handle: string) => void;
  onPickSlash: (cmd: string) => void;
}

export function ComposerSuggestionPopover({
  mentionCandidates,
  slashCandidates,
  activeSuggestion,
  onHoverIndex,
  onPickMention,
  onPickSlash,
}: ComposerSuggestionPopoverProps) {
  return (
    <>
      {mentionCandidates.length > 0 && (
        <div
          className="slash-popover"
          role="listbox"
          aria-label="Mention bot suggestions"
          data-glass-island="composer-popover"
          data-glass-layer="3"
          data-glass-variant="overlay"
        >
          {mentionCandidates.map((cand, idx) => (
            <button
              key={cand.handle}
              type="button"
              className={idx === activeSuggestion ? "palette-item selected" : "palette-item"}
              onMouseEnter={() => onHoverIndex(idx)}
              onClick={() => onPickMention(cand.handle)}
            >
              <span className="palette-item-label">
                <strong>@{cand.handle}</strong> · {cand.label}
              </span>
              {cand.gateway && <span className="badge">{cand.gateway}</span>}
            </button>
          ))}
        </div>
      )}

      {slashCandidates.length > 0 && (
        <div
          className="slash-popover"
          role="listbox"
          aria-label="Slash command suggestions"
          data-glass-island="composer-popover"
          data-glass-layer="3"
          data-glass-variant="overlay"
        >
          {slashCandidates.map((item, idx) => (
            <button
              key={item.cmd}
              type="button"
              className={idx === activeSuggestion ? "palette-item selected" : "palette-item"}
              onMouseEnter={() => onHoverIndex(idx)}
              onClick={() => onPickSlash(item.cmd)}
            >
              <span className="palette-item-label">
                <strong>{item.cmd}</strong>
              </span>
              <span className="pane-subtitle palette-item-hint">{item.desc}</span>
            </button>
          ))}
        </div>
      )}
    </>
  );
}
