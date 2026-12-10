import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from "react";
import { useModalDismiss } from "../hooks/useModalDismiss";
import type { CoreCommand, GatewayView } from "../types/core";
import { resolveProfileAvatar } from "../utils/avatars";
import { Avatar } from "./Avatar";
import { IconClose } from "./Icons";

const ALLOWED_AVATAR_MIME = new Set(["image/png", "image/jpeg", "image/webp"]);
const MAX_AVATAR_BYTES = 2 * 1024 * 1024;

interface PersonaEditorModalProps {
  open: boolean;
  gateway: GatewayView | null;
  profileName: string;
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

interface InitialPersonaSnapshot {
  displayName: string;
  botTitle: string;
  description: string;
  soul: string;
  avatarSrc: string | null;
}

export function PersonaEditorModal({
  open,
  gateway,
  profileName,
  onClose,
  onDispatch,
}: PersonaEditorModalProps) {
  const profileInfo = gateway?.profiles.find((p) => p.name === profileName) ?? null;
  const currentAvatar = resolveProfileAvatar(
    gateway ? [gateway] : [],
    gateway?.gateway_id,
    profileName,
  );

  const [displayName, setDisplayName] = useState("");
  const [botTitle, setBotTitle] = useState("");
  const [description, setDescription] = useState("");
  const [soul, setSoul] = useState("");
  const [avatarDataUrl, setAvatarDataUrl] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const initialRef = useRef<InitialPersonaSnapshot>({
    displayName: "",
    botTitle: "",
    description: "",
    soul: "",
    avatarSrc: null,
  });
  const dismiss = useModalDismiss(open, onClose);

  useEffect(() => {
    if (!open) return;
    const init: InitialPersonaSnapshot = {
      displayName: profileInfo?.display_name ?? gateway?.display_name ?? profileName,
      botTitle: profileInfo?.bot_title ?? "",
      description: profileInfo?.description ?? "",
      soul: profileInfo?.soul ?? "",
      avatarSrc: currentAvatar,
    };
    initialRef.current = init;
    setDisplayName(init.displayName);
    setBotTitle(init.botTitle);
    setDescription(init.description);
    setSoul(init.soul);
    setAvatarDataUrl(init.avatarSrc);
    setError(null);
    setSaving(false);
  }, [open, gateway?.gateway_id, gateway?.display_name, profileName, profileInfo, currentAvatar]);

  if (!open || !gateway) return null;

  const init = initialRef.current;
  const nextName = displayName.trim();
  const nextTitle = botTitle.trim();
  const nextDesc = description.trim();
  const nextSoul = soul.trim();
  const hasChanges =
    nextName !== init.displayName ||
    nextTitle !== init.botTitle ||
    nextDesc !== init.description ||
    nextSoul !== init.soul ||
    avatarDataUrl !== init.avatarSrc;

  const handleFileChange = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    if (!ALLOWED_AVATAR_MIME.has(file.type)) {
      setError("Avatar must be a PNG, JPEG, or WebP image.");
      e.target.value = "";
      return;
    }
    if (file.size > MAX_AVATAR_BYTES) {
      setError("Avatar image must be 2 MB or smaller.");
      e.target.value = "";
      return;
    }
    setError(null);
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        setAvatarDataUrl(reader.result);
      }
    };
    reader.onerror = () => {
      setError("Failed to read avatar file.");
    };
    reader.readAsDataURL(file);
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (saving || !nextName || !hasChanges) return;

    const cmd: Extract<CoreCommand, { command: "update_profile_persona" }> = {
      command: "update_profile_persona",
      gateway_id: gateway.gateway_id,
      profile: profileName,
    };
    if (nextName !== init.displayName) cmd.display_name = nextName;
    if (nextTitle !== init.botTitle) cmd.bot_title = nextTitle;
    if (nextDesc !== init.description) cmd.description = nextDesc;
    if (nextSoul !== init.soul) cmd.soul = nextSoul;
    if (avatarDataUrl !== init.avatarSrc) {
      if (avatarDataUrl === null) {
        cmd.avatar_data_url = null;
        cmd.clear_avatar = true;
      } else {
        cmd.avatar_data_url = avatarDataUrl;
      }
    }

    setError(null);
    setSaving(true);
    try {
      await onDispatch(cmd);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Edit Agent Persona"
      onMouseDown={dismiss.onBackdropMouseDown}
      onClick={dismiss.onBackdropClick}
    >
      <div
        className="modal-card persona-modal"
        data-glass-island="modal-persona-editor"
        data-glass-layer="3"
        data-glass-variant="overlay"
      >
        <div className="row-between">
          <div>
            <h2 className="pane-title">Edit Agent Persona</h2>
            <span className="pane-subtitle">
              {gateway.display_name} · profile {profileName}
            </span>
          </div>
          <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
            <IconClose size={15} />
          </button>
        </div>

        {error && (
          <div className="banner-alert" role="alert">
            <span>{error}</span>
          </div>
        )}

        <form className="stack" onSubmit={handleSubmit}>
          <div className="persona-avatar-row">
            <Avatar
              src={avatarDataUrl}
              name={displayName || profileName}
              seed={`${gateway.gateway_id}:${profileName}`}
              size="lg"
            />
            <div className="stack" style={{ gap: 6, flex: 1 }}>
              <label className="btn persona-upload-label">
                <span>Upload Avatar</span>
                <input
                  type="file"
                  accept="image/png,image/jpeg,image/webp"
                  aria-label="Upload avatar image"
                  className="sr-only"
                  onChange={handleFileChange}
                />
              </label>
              {avatarDataUrl && (
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => setAvatarDataUrl(null)}
                >
                  Clear Avatar
                </button>
              )}
            </div>
          </div>

          <div className="row" style={{ gap: 8 }}>
            <label className="stack" style={{ gap: 4, flex: 1 }}>
              <span className="meta-text">Display Name</span>
              <input
                aria-label="Display Name"
                className="input"
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder="Agent display name"
              />
            </label>

            <label className="stack" style={{ gap: 4, flex: 1 }}>
              <span className="meta-text">Bot Title</span>
              <input
                aria-label="Bot Title"
                className="input"
                value={botTitle}
                onChange={(e) => setBotTitle(e.target.value)}
                placeholder="Optional role title"
              />
            </label>
          </div>

          <label className="stack" style={{ gap: 4 }}>
            <span className="meta-text">Description</span>
            <input
              aria-label="Description"
              className="input"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Short role or focus summary"
            />
          </label>

          <label className="stack" style={{ gap: 4 }}>
            <span className="meta-text">SOUL / Persona</span>
            <textarea
              aria-label="SOUL and Persona instructions"
              className="textarea"
              rows={5}
              value={soul}
              onChange={(e) => setSoul(e.target.value)}
              placeholder="Core behavioral instructions, voice, and constraints..."
            />
          </label>

          <div className="row-between">
            <button type="button" className="btn btn-ghost" onClick={onClose}>
              Cancel
            </button>
            <button
              type="submit"
              className="btn btn-accent"
              disabled={saving || !nextName || !hasChanges}
            >
              {saving ? "Saving..." : "Save Persona"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
