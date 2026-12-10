import { useEffect, useMemo, useState } from "react";
import type { CoreCommand, GatewayView, UnifiedConversationSummary } from "../types/core";
import { resolveProfileAvatar } from "../utils/avatars";
import { Avatar } from "./Avatar";
import { MarkdownEditor } from "./MarkdownEditor";

interface SoulPanelProps {
  conversation: UnifiedConversationSummary;
  gateway: GatewayView | null;
  onEditPersona?: (gatewayId: string, profile: string) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function SoulPanel({
  conversation,
  gateway,
  onEditPersona,
  onDispatch,
}: SoulPanelProps) {
  const profileName = conversation.profile ?? "default";
  const profile = gateway?.profiles.find((p) => p.name === profileName) ?? null;
  const savedSoul = profile?.soul ?? "";
  const [draft, setDraft] = useState(savedSoul);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    setDraft(savedSoul);
    setError(null);
    setSaved(false);
  }, [conversation.id, profileName, savedSoul]);

  const dirty = draft !== savedSoul;
  const displayName = profile?.display_name || conversation.title || profileName;
  const avatar = useMemo(
    () => resolveProfileAvatar(gateway ? [gateway] : [], gateway?.gateway_id, profileName),
    [gateway, profileName],
  );

  const save = async () => {
    if (!gateway || !dirty || saving) return;
    setSaving(true);
    setError(null);
    try {
      await onDispatch({
        command: "update_profile_persona",
        gateway_id: gateway.gateway_id,
        profile: profileName,
        soul: draft,
      });
      setSaved(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="soul-panel">
      <div className="soul-identity">
        <Avatar
          src={avatar}
          name={displayName}
          seed={`${gateway?.gateway_id ?? conversation.gateway_id}:${profileName}`}
          size="sm"
        />
        <div className="soul-identity-copy">
          <strong>{displayName}</strong>
          <span>{profileName} · soul.md</span>
        </div>
        <span className={dirty ? "soul-state dirty" : "soul-state"}>
          {dirty ? "Unsaved" : saved ? "Saved" : "Synced"}
        </span>
      </div>

      {error && (
        <div className="banner-alert" role="alert">
          {error}
        </div>
      )}

      <div className="soul-editor-wrap">
        <MarkdownEditor
          value={draft}
          onChange={(value) => {
            setDraft(value);
            setSaved(false);
          }}
          ariaLabel="SOUL markdown editor"
          placeholder="Write the agent's SOUL: voice, constraints, operating principles..."
          rows={18}
        />
      </div>

      <div className="soul-footer">
        <span className="meta-text">{draft.length.toLocaleString()} chars</span>
        <div className="row" style={{ gap: 6 }}>
          {onEditPersona && gateway && (
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => onEditPersona(gateway.gateway_id, profileName)}
            >
              Persona
            </button>
          )}
          <button
            type="button"
            className="btn btn-accent"
            disabled={!dirty || saving || !gateway}
            onClick={() => void save()}
          >
            {saving ? "Saving..." : "Save SOUL"}
          </button>
        </div>
      </div>
    </div>
  );
}
