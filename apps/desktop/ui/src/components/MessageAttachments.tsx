import type { MessageAttachment } from "../types/core";
import { openImageViewer } from "./ImageViewer";
import { IconFile } from "./Icons";

function formatBytes(bytes?: number | null): string {
  if (!bytes) return "";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function imageSrc(attachment: MessageAttachment): string | null {
  const candidate = attachment.url || attachment.path;
  if (!candidate) return null;
  return candidate;
}

export function MessageAttachments({ attachments }: { attachments: MessageAttachment[] }) {
  if (attachments.length === 0) return null;

  return (
    <div className="msg-attachments">
      {attachments.map((attachment, index) => {
        const src = attachment.mime.startsWith("image/") ? imageSrc(attachment) : null;
        if (src) {
          const name = attachment.name || `image-${index + 1}`;
          return (
            <button
              key={`${attachment.path}:${index}`}
              type="button"
              className="msg-image-button"
              title={name}
              onClick={() => openImageViewer({ src, alt: name })}
            >
              <img className="msg-image" src={src} alt={name} loading="lazy" />
            </button>
          );
        }
        return (
          <div key={`${attachment.path}:${index}`} className="msg-file-chip" title={attachment.name || attachment.path}>
            <span className="msg-file-icon" aria-hidden="true">
              <IconFile size={15} />
            </span>
            <span className="msg-file-copy">
              <strong>{attachment.name || attachment.path.split("/").pop() || "File"}</strong>
              <span>
                {attachment.mime}
                {attachment.size ? ` · ${formatBytes(attachment.size)}` : ""}
              </span>
            </span>
          </div>
        );
      })}
    </div>
  );
}
