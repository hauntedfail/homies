import { useEffect, useState } from "react";

export interface ImageViewerPayload {
  src: string;
  alt?: string;
}

const OPEN_EVENT = "homies:open-image";

export function openImageViewer(payload: ImageViewerPayload) {
  window.dispatchEvent(new CustomEvent<ImageViewerPayload>(OPEN_EVENT, { detail: payload }));
}

export function ImageViewerHost() {
  const [image, setImage] = useState<ImageViewerPayload | null>(null);
  const [zoomed, setZoomed] = useState(false);

  useEffect(() => {
    const onOpen = (event: Event) => {
      const detail = (event as CustomEvent<ImageViewerPayload>).detail;
      if (!detail?.src) return;
      setImage(detail);
      setZoomed(false);
    };
    window.addEventListener(OPEN_EVENT, onOpen);
    return () => window.removeEventListener(OPEN_EVENT, onOpen);
  }, []);

  useEffect(() => {
    if (!image) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setImage(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [image]);

  if (!image) return null;

  return (
    <div
      className="lightbox-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label={image.alt || "Image viewer"}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) setImage(null);
      }}
    >
      <div className="lightbox-toolbar">
        <span className="meta-text">{image.alt || "Image"}</span>
        <div className="row" style={{ gap: 6 }}>
          <button
            type="button"
            className="btn btn-ghost"
            onClick={() => setZoomed((value) => !value)}
          >
            {zoomed ? "Fit" : "Zoom"}
          </button>
          <a
            className="btn btn-ghost"
            href={image.src}
            download={image.alt || "image"}
            target="_blank"
            rel="noreferrer"
          >
            Download
          </a>
          <button
            type="button"
            className="btn btn-ghost"
            aria-label="Close image viewer"
            onClick={() => setImage(null)}
          >
            Close
          </button>
        </div>
      </div>
      <div className="lightbox-stage">
        <img
          className={zoomed ? "lightbox-img zoomed" : "lightbox-img"}
          src={image.src}
          alt={image.alt || ""}
          onClick={() => setZoomed((value) => !value)}
        />
        {image.alt && <p className="lightbox-caption">{image.alt}</p>}
      </div>
    </div>
  );
}
