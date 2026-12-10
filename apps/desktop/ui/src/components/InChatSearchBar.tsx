interface InChatSearchBarProps {
  open: boolean;
  query: string;
  matchCount: number;
  onChangeQuery: (q: string) => void;
  onClose: () => void;
}

export function InChatSearchBar({
  open,
  query,
  matchCount,
  onChangeQuery,
  onClose,
}: InChatSearchBarProps) {
  if (!open) return null;

  return (
    <div className="timeline-subbar" role="search" aria-label="In-chat message search">
      <input
        autoFocus
        aria-label="Search in chat"
        className="input"
        placeholder="Filter messages in this conversation..."
        value={query}
        onChange={(e) => onChangeQuery(e.target.value)}
      />
      {query.trim() && <span className="meta-text">{matchCount} matches</span>}
      <button type="button" className="btn btn-ghost" onClick={onClose}>
        Close
      </button>
    </div>
  );
}
