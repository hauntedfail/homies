import { useEffect, useState, type ReactNode } from "react";
import type { GroupMemberAvatarTile } from "../utils/avatars";
import { IconUsers } from "./Icons";

export type AvatarSize = "xs" | "sm" | "md" | "lg" | "xl";
export type AvatarVariant = "circle" | "rounded" | "group";
export type AvatarPresence = "none" | "online" | "working" | "waiting" | "offline";

interface AvatarProps {
  src?: string | null;
  name: string;
  seed?: string;
  size?: AvatarSize;
  variant?: AvatarVariant;
  presence?: AvatarPresence;
  memberAvatars?: GroupMemberAvatarTile[];
  badge?: ReactNode;
  className?: string;
  ariaLabel?: string;
}

function avatarHueClass(seed: string): string {
  let hash = 0;
  for (let i = 0; i < seed.length; i++) {
    hash = (hash * 31 + seed.charCodeAt(i)) | 0;
  }
  return `hue-${Math.abs(hash) % 6}`;
}

function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  return name.trim().slice(0, 2).toUpperCase() || "HM";
}

export function Avatar({
  src,
  name,
  seed,
  size = "md",
  variant = "circle",
  presence = "none",
  memberAvatars,
  badge,
  className = "",
  ariaLabel,
}: AvatarProps) {
  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    setImgFailed(false);
  }, [src]);

  const showImg = Boolean(src) && !imgFailed;
  const compositeTiles =
    variant === "group" && !showImg && memberAvatars && memberAvatars.length >= 2
      ? memberAvatars.slice(0, 4)
      : null;
  const hue = avatarHueClass(seed ?? name);
  const classes = [
    "chat-avatar",
    `avatar-${size}`,
    `avatar-${variant}`,
    hue,
    presence !== "none" ? `presence-${presence}` : "",
    className,
  ]
    .filter(Boolean)
    .join(" ");

  const groupBadge =
    badge ??
    (variant === "group" ? (
      <span className="chat-avatar-lock" title="Multiplayer Group" aria-hidden="true">
        <IconUsers size={9} />
      </span>
    ) : null);

  return (
    <div className={classes} aria-label={ariaLabel}>
      {showImg ? (
        <img
          src={src!}
          alt={ariaLabel ?? name}
          className="chat-avatar-img"
          onError={() => setImgFailed(true)}
        />
      ) : compositeTiles ? (
        <div
          className={
            compositeTiles.length <= 2
              ? "avatar-composite-grid two"
              : "avatar-composite-grid four"
          }
          aria-hidden="true"
        >
          {compositeTiles.map((tile, idx) => (
            <span
              key={`${tile.seed}-${idx}`}
              className={`avatar-composite-tile ${avatarHueClass(tile.seed)}`}
            >
              {tile.src ? (
                <img src={tile.src} alt="" className="avatar-composite-img" />
              ) : (
                <span>{initials(tile.name).slice(0, 1)}</span>
              )}
            </span>
          ))}
        </div>
      ) : (
        <span className="chat-avatar-initials" aria-hidden={Boolean(ariaLabel)}>
          {initials(name)}
        </span>
      )}
      {groupBadge}
    </div>
  );
}
