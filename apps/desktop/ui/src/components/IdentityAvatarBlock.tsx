import { useEffect, useRef, useState, type ChangeEvent, type MouseEvent } from "react";
import { createPortal } from "react-dom";
import { Avatar } from "./Avatar";
import { IconClose, IconMoreHorizontal } from "./Icons";

const ALLOWED_AVATAR_MIME = new Set(["image/png", "image/jpeg", "image/webp"]);
const MAX_AVATAR_BYTES = 2 * 1024 * 1024;
const FOCUSABLE_SELECTOR =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

interface IdentityAvatarBlockProps {
  avatarSrc: string | null;
  displayName: string;
  seed: string;
  canEdit: boolean;
  busy: boolean;
  onChangeAvatar: (dataUrl: string) => Promise<void>;
  onRemoveAvatar: () => Promise<void>;
}

export function IdentityAvatarBlock({
  avatarSrc,
  displayName,
  seed,
  canEdit,
  busy,
  onChangeAvatar,
  onRemoveAvatar,
}: IdentityAvatarBlockProps) {
  const [menuOpen, setMenuOpen] = useState(false);
  const [lightboxOpen, setLightboxOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const shellRef = useRef<HTMLDivElement>(null);
  const optionsBtnRef = useRef<HTMLButtonElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const lightboxRef = useRef<HTMLDivElement>(null);
  const lightboxCloseBtnRef = useRef<HTMLButtonElement>(null);
  const backdropPointerDownRef = useRef(false);

  useEffect(() => {
    if (!menuOpen) return;
    const onPointerDown = (event: globalThis.MouseEvent) => {
      if (shellRef.current && event.target instanceof Node && !shellRef.current.contains(event.target)) {
        setMenuOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        setMenuOpen(false);
        optionsBtnRef.current?.focus();
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown, true);
    };
  }, [menuOpen]);

  useEffect(() => {
    if (!lightboxOpen) return;
    lightboxCloseBtnRef.current?.focus();

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        setLightboxOpen(false);
        return;
      }
      if (event.key === "Tab" && lightboxRef.current) {
        const focusables = Array.from(
          lightboxRef.current.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR),
        );
        if (focusables.length === 0) {
          event.preventDefault();
          return;
        }
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (event.shiftKey) {
          if (document.activeElement === first || !lightboxRef.current.contains(document.activeElement)) {
            event.preventDefault();
            last.focus();
          }
        } else if (
          document.activeElement === last ||
          !lightboxRef.current.contains(document.activeElement)
        ) {
          event.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      optionsBtnRef.current?.focus();
    };
  }, [lightboxOpen]);

  const openLightbox = () => {
    if (!avatarSrc) return;
    setMenuOpen(false);
    setLightboxOpen(true);
  };

  const handleFileChange = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    if (!ALLOWED_AVATAR_MIME.has(file.type)) {
      setError("Avatar must be a PNG, JPEG, or WebP image.");
      return;
    }
    if (file.size > MAX_AVATAR_BYTES) {
      setError("Avatar image must be 2 MB or smaller.");
      return;
    }
    setError(null);
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        void onChangeAvatar(reader.result).catch((err) => {
          setError(err instanceof Error ? err.message : String(err));
        });
      }
    };
    reader.onerror = () => {
      setError("Failed to read avatar file.");
    };
    reader.readAsDataURL(file);
  };

  const handleRemove = () => {
    setMenuOpen(false);
    setError(null);
    void onRemoveAvatar().catch((err) => {
      setError(err instanceof Error ? err.message : String(err));
    });
  };

  const onBackdropMouseDown = (event: MouseEvent<HTMLDivElement>) => {
    backdropPointerDownRef.current = event.target === event.currentTarget;
  };

  const onBackdropClick = (event: MouseEvent<HTMLDivElement>) => {
    const shouldClose = event.target === event.currentTarget && backdropPointerDownRef.current;
    backdropPointerDownRef.current = false;
    if (shouldClose) {
      setLightboxOpen(false);
    }
  };

  return (
    <div className="identity-avatar-section">
      <div className="identity-avatar-shell" ref={shellRef}>
        <div className="identity-avatar-frame">
          {avatarSrc ? (
            <img src={avatarSrc} alt={`${displayName} avatar`} className="identity-avatar-img" />
          ) : (
            <Avatar
              src={null}
              name={displayName}
              seed={seed}
              size="xl"
              className="identity-avatar-fallback"
            />
          )}
        </div>

        <button
          ref={optionsBtnRef}
          type="button"
          className="identity-avatar-options-btn"
          aria-label="Avatar options"
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          disabled={busy}
          onClick={() => setMenuOpen((open) => !open)}
        >
          <IconMoreHorizontal size={15} />
        </button>

        <input
          ref={fileInputRef}
          type="file"
          accept="image/png,image/jpeg,image/webp"
          aria-label="Choose avatar image"
          hidden
          disabled={!canEdit || busy}
          onChange={handleFileChange}
        />

        {menuOpen && (
          <div className="identity-avatar-menu" role="menu" aria-label="Avatar actions">
            <button
              type="button"
              role="menuitem"
              className="row-context-item"
              disabled={!canEdit || busy}
              onClick={() => {
                setMenuOpen(false);
                setError(null);
                fileInputRef.current?.click();
              }}
            >
              Change
            </button>
            <button
              type="button"
              role="menuitem"
              className="row-context-item"
              disabled={!canEdit || !avatarSrc || busy}
              onClick={handleRemove}
            >
              Remove
            </button>
            <button
              type="button"
              role="menuitem"
              className="row-context-item"
              disabled={!avatarSrc}
              onClick={openLightbox}
            >
              Expand
            </button>
          </div>
        )}
      </div>

      {error && (
        <div className="banner-alert identity-inline-alert" role="alert">
          <span>{error}</span>
        </div>
      )}

      {lightboxOpen && avatarSrc && createPortal(
        <div
          ref={lightboxRef}
          className="identity-lightbox-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={`${displayName} avatar preview`}
          onMouseDown={onBackdropMouseDown}
          onClick={onBackdropClick}
        >
          <div className="identity-lightbox-frame">
            <button
              ref={lightboxCloseBtnRef}
              type="button"
              className="icon-btn identity-lightbox-close"
              aria-label="Close avatar preview"
              onClick={() => setLightboxOpen(false)}
            >
              <IconClose size={15} />
            </button>
            <img
              src={avatarSrc}
              alt={`${displayName} full avatar`}
              className="identity-lightbox-img"
            />
          </div>
        </div>, document.body,
      )}
    </div>
  );
}
