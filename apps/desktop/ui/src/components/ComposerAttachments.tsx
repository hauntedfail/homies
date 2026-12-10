import type { ChangeEvent, RefObject } from "react";
import type { ComposerAttachment } from "../types/core";
import { IconClose, IconFile, IconPaperclip } from "./Icons";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

interface ComposerAttachmentsProps {
  attachments: ComposerAttachment[];
  error: string | null;
  fileInputRef: RefObject<HTMLInputElement | null>;
  onChange: (event: ChangeEvent<HTMLInputElement>) => void;
  onRemove: (id: string) => void;
}

export function ComposerAttachments({
  attachments,
  error,
  fileInputRef,
  onChange,
  onRemove,
}: ComposerAttachmentsProps) {
  return (
    <>
      <input
        ref={fileInputRef}
        type="file"
        multiple
        className="sr-only"
        aria-label="Attach files"
        onChange={onChange}
      />
      {(attachments.length > 0 || error) && (
        <div className="composer-attachments" aria-live="polite">
          {attachments.map((attachment) => (
            <div key={attachment.id} className="composer-attachment">
              {attachment.mime.startsWith("image/") ? (
                <img
                  className="composer-attachment-thumb"
                  src={attachment.dataUrl}
                  alt={attachment.name}
                />
              ) : (
                <span className="composer-attachment-icon" aria-hidden="true">
                  <IconFile size={14} />
                </span>
              )}
              <span className="composer-attachment-copy">
                <strong>{attachment.name}</strong>
                <span>{formatBytes(attachment.size)}</span>
              </span>
              <button
                type="button"
                className="composer-attachment-remove"
                aria-label={`Remove ${attachment.name}`}
                onClick={() => onRemove(attachment.id)}
              >
                <IconClose size={11} />
              </button>
            </div>
          ))}
          {error && <span className="composer-attachment-error">{error}</span>}
        </div>
      )}
    </>
  );
}

export function ComposerAttachButton({
  onClick,
  disabled = false,
}: {
  onClick: () => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      className="icon-btn composer-attach-btn"
      title="Attach image or file"
      aria-label="Attach image or file"
      disabled={disabled}
      onClick={onClick}
    >
      <IconPaperclip size={15} />
    </button>
  );
}
