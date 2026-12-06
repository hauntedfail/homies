import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import type { LightboxMedia } from "../state/useHomiesStore";
import { IconClose, IconLock } from "./Icons";

interface MediaLightboxProps {
  media: LightboxMedia | null;
  onClose: () => void;
}

export function MediaLightbox({ media, onClose }: MediaLightboxProps) {
  const [zoomed, setZoomed] = useState(false);

  useEffect(() => {
    setZoomed(false);
  }, [media?.src]);

  useEffect(() => {
    if (!media) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [media, onClose]);

  if (!media) return null;

  return createPortal(
    <div
      className="lightbox-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Media Lightbox"
      onClick={onClose}
    >
      <div className="lightbox-toolbar" onClick={(e) => e.stopPropagation()}>
        <div className="row" style={{ gap: 8 }}>
          {media.isVaulted && (
            <span className="pill-micro pill-accent">
              <IconLock size={12} /> Vault Decrypted
            </span>
          )}
          <button
            type="button"
            className="glass-pill-btn"
            onClick={() => setZoomed((z) => !z)}
          >
            {zoomed ? "Fit" : "Zoom 1.5x"}
          </button>
        </div>
        <button
          type="button"
          className="icon-circle-btn"
          aria-label="Close Lightbox"
          onClick={onClose}
        >
          <IconClose size={16} />
        </button>
      </div>

      <div className="lightbox-stage" onClick={(e) => e.stopPropagation()}>
        <img
          src={media.src}
          alt={media.caption || "Image preview"}
          className={zoomed ? "lightbox-img zoomed" : "lightbox-img"}
          onClick={() => setZoomed((z) => !z)}
        />
        {media.caption && <p className="lightbox-caption">{media.caption}</p>}
      </div>
    </div>,
    document.body,
  );
}
