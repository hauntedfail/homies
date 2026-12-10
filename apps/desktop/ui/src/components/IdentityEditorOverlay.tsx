import { useCallback, useEffect, useRef, useState } from "react";
import { IconClose } from "./Icons";
import { MarkdownEditor } from "./MarkdownEditor";

export interface IdentitySaveOutcome {
  updatedAt?: string | null;
}

interface IdentityEditorOverlayProps {
  chipLabel: string;
  initialContent: string;
  readOnly: boolean;
  placeholder?: string;
  onSave?: (content: string) => Promise<IdentitySaveOutcome>;
  onSaved?: (content: string, updatedAt: string | null) => void;
  onClose: () => void;
}

export function IdentityEditorOverlay({
  chipLabel,
  initialContent,
  readOnly,
  placeholder,
  onSave,
  onSaved,
  onClose,
}: IdentityEditorOverlayProps) {
  const [savedContent, setSavedContent] = useState(initialContent);
  const [draft, setDraft] = useState(initialContent);
  const [saving, setSaving] = useState(false);
  const [statusLabel, setStatusLabel] = useState<"idle" | "saved" | "stale">("idle");
  const [error, setError] = useState<string | null>(null);
  const [confirmDiscard, setConfirmDiscard] = useState(false);

  const draftRef = useRef(initialContent);
  const savedContentRef = useRef(initialContent);
  const inFlightPromiseRef = useRef<Promise<void> | null>(null);
  const mountedRef = useRef(true);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const closeBtnRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (readOnly) {
      closeBtnRef.current?.focus();
    } else {
      textareaRef.current?.focus();
    }
  }, [readOnly]);

  const isDirty = !readOnly && draft !== savedContent;

  const handleDraftChange = useCallback((next: string) => {
    draftRef.current = next;
    setDraft(next);
    setError(null);
    setConfirmDiscard(false);
    setStatusLabel((prev) => (prev === "saved" ? "idle" : prev));
  }, []);

  const requestClose = useCallback(() => {
    if (inFlightPromiseRef.current) return;
    if (readOnly || draftRef.current === savedContentRef.current) {
      onClose();
      return;
    }
    setConfirmDiscard(true);
  }, [onClose, readOnly]);

  const handleSave = useCallback(async () => {
    if (readOnly || !onSave) return;

    // Collapse rapid saves while a write is already in flight into a single RPC.
    if (inFlightPromiseRef.current) {
      return inFlightPromiseRef.current;
    }

    const submitted = draftRef.current;
    // Saving unchanged content issues zero writes and closes cleanly.
    if (submitted === savedContentRef.current) {
      onClose();
      return;
    }

    setSaving(true);
    setError(null);
    setConfirmDiscard(false);

    const run = (async () => {
      try {
        const outcome = await onSave(submitted);
        savedContentRef.current = submitted;
        if (!mountedRef.current) return;
        setSavedContent(submitted);
        onSaved?.(submitted, outcome.updatedAt ?? null);

        if (draftRef.current === submitted) {
          setStatusLabel("saved");
        } else {
          // Draft diverged mid-flight: never report it as saved.
          setStatusLabel("stale");
        }
      } catch (err) {
        if (!mountedRef.current) return;
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        inFlightPromiseRef.current = null;
        if (mountedRef.current) {
          setSaving(false);
        }
      }
    })();

    inFlightPromiseRef.current = run;
    return run;
  }, [onClose, onSave, onSaved, readOnly]);

  const handleKeyDown = (event: React.KeyboardEvent) => {
    if (!readOnly && (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
      event.preventDefault();
      event.stopPropagation();
      void handleSave();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      requestClose();
    }
  };

  return (
    <div
      className="identity-editor-overlay"
      onKeyDown={handleKeyDown}
      role="region"
      aria-label={`${chipLabel} editor`}
    >
      <header className="identity-editor-header">
        <div className="row" style={{ gap: 6, minWidth: 0 }}>
          <span className="identity-editor-chip">{chipLabel}</span>
          {readOnly ? (
            <span className="status-tag">Read-only</span>
          ) : isDirty ? (
            <span className="identity-editor-state dirty">Unsaved</span>
          ) : statusLabel === "saved" ? (
            <span className="identity-editor-state saved">Saved</span>
          ) : null}
        </div>
        <button
          ref={closeBtnRef}
          type="button"
          className="icon-btn"
          aria-label="Close editor"
          disabled={saving}
          onClick={requestClose}
        >
          <IconClose size={15} />
        </button>
      </header>

      {error && (
        <div className="banner-alert identity-editor-banner" role="alert">
          <span>{error}</span>
        </div>
      )}

      {confirmDiscard && (
        <div className="banner-alert banner-warn identity-editor-banner" role="alert">
          <span>Discard unsaved changes?</span>
          <div className="row" style={{ gap: 6 }}>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => {
                setConfirmDiscard(false);
                textareaRef.current?.focus();
              }}
            >
              Keep editing
            </button>
            <button type="button" className="btn btn-danger" onClick={onClose}>
              Discard
            </button>
          </div>
        </div>
      )}

      <div className="identity-editor-body">
        <MarkdownEditor
          value={draft}
          onChange={handleDraftChange}
          ariaLabel={readOnly ? `${chipLabel} snapshot` : `${chipLabel} markdown editor`}
          placeholder={placeholder}
          readOnly={readOnly}
          toolbar="compact"
          showPreview={false}
          className="identity-md-editor"
          textareaRef={textareaRef}
        />
      </div>

      {!readOnly && (
        <footer className="identity-editor-footer">
          <span className="meta-text">
            {statusLabel === "stale" && isDirty
              ? "Edited while saving"
              : `${draft.length.toLocaleString()} chars`}
          </span>
          <div className="row" style={{ gap: 6 }}>
            <button type="button" className="btn btn-ghost" disabled={saving} onClick={requestClose}>
              Cancel
            </button>
            <button
              type="button"
              className="btn btn-accent"
              disabled={saving}
              onClick={() => void handleSave()}
            >
              {saving ? "Saving..." : "Save"}
            </button>
          </div>
        </footer>
      )}
    </div>
  );
}
