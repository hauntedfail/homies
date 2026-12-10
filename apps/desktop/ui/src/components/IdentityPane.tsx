import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { CoreBridge } from "../ipc/bridge";
import {
  type CoreCommand,
  type GatewayView,
  type IdentityFileId,
  type UnifiedConversationSummary,
} from "../types/core";
import { resolveProfileAvatar } from "../utils/avatars";
import {
  formatIdentityDate,
  resolveActiveProfileName,
  resolveIdentityStatusLabel,
} from "../utils/identityMemory";
import { IconIdentity, IconMemory, IconSparkModel, IconUser } from "./Icons";
import { IdentityAvatarBlock } from "./IdentityAvatarBlock";
import { IdentityEditorOverlay, type IdentitySaveOutcome } from "./IdentityEditorOverlay";

interface IdentityPaneProps {
  conversation: UnifiedConversationSummary;
  gateway: GatewayView | null;
  bridge?: CoreBridge;
  onDispatch: (command: CoreCommand) => Promise<void>;
  onDispatchStrict?: (command: CoreCommand) => Promise<void>;
}

interface IdentityCardState {
  loading: boolean;
  available: boolean;
  writable: boolean;
  content: string;
  updatedAt: string | null;
  reason: string | null;
}

type EditorTarget =
  | { kind: "file"; file: IdentityFileId }
  | { kind: "description" };

interface IdentityCardMeta {
  id: IdentityFileId;
  icon: ReactNode;
}

const CARD_META: readonly IdentityCardMeta[] = [
  { id: "SOUL.md", icon: <IconSparkModel size={16} /> },
  { id: "MEMORY.md", icon: <IconMemory size={16} /> },
  { id: "IDENTITY.md", icon: <IconIdentity size={16} /> },
  { id: "USER.md", icon: <IconUser size={16} /> },
];

function createInitialFilesState(loading: boolean): Record<IdentityFileId, IdentityCardState> {
  const empty = (isLoading: boolean): IdentityCardState => ({
    loading: isLoading,
    available: false,
    writable: false,
    content: "",
    updatedAt: null,
    reason: isLoading ? null : "Not available on this gateway",
  });
  return {
    "SOUL.md": empty(loading),
    "IDENTITY.md": empty(loading),
    "MEMORY.md": empty(loading),
    "USER.md": empty(loading),
  };
}

export function IdentityPane({
  conversation,
  gateway,
  bridge,
  onDispatch,
  onDispatchStrict,
}: IdentityPaneProps) {
  const submit = onDispatchStrict ?? onDispatch;
  const gatewayId = gateway?.gateway_id ?? null;
  const profileName = resolveActiveProfileName(conversation, gateway);
  const profile = useMemo(
    () => (profileName ? (gateway?.profiles.find((p) => p.name === profileName) ?? null) : null),
    [gateway, profileName],
  );
  const canEditProfile = Boolean(gatewayId && profileName && gateway?.connected);

  const [filesById, setFilesById] = useState<Record<IdentityFileId, IdentityCardState>>(() =>
    createInitialFilesState(Boolean(gatewayId && profileName)),
  );
  const [avatarBusy, setAvatarBusy] = useState(false);
  const [editorTarget, setEditorTarget] = useState<EditorTarget | null>(null);

  const editorTriggerRef = useRef<HTMLElement | null>(null);
  const wasEditorOpenRef = useRef(false);

  const displayName =
    profile?.display_name?.trim() || conversation.title || profileName || "Agent";
  const statusLabel = resolveIdentityStatusLabel(conversation, gateway);
  const avatarSrc = useMemo(
    () =>
      gatewayId && profileName
        ? resolveProfileAvatar(gateway ? [gateway] : [], gatewayId, profileName)
        : null,
    [gateway, gatewayId, profileName],
  );
  const descriptionText = profile?.description?.trim() ?? "";

  useEffect(() => {
    if (editorTarget) {
      wasEditorOpenRef.current = true;
      return;
    }
    if (wasEditorOpenRef.current) {
      wasEditorOpenRef.current = false;
      const trigger = editorTriggerRef.current;
      editorTriggerRef.current = null;
      if (trigger && trigger.isConnected) {
        trigger.focus();
      }
    }
  }, [editorTarget]);

  useEffect(() => {
    if (!gatewayId || !profileName) {
      setFilesById(createInitialFilesState(false));
      return;
    }

    let cancelled = false;
    setFilesById(createInitialFilesState(true));

    for (const { id } of CARD_META) {
      const load = async () => {
        let state = createInitialFilesState(false)[id];
        if (bridge?.readIdentityFile) {
          try {
            const result = await bridge.readIdentityFile(gatewayId, profileName, id);
            if (result.available && typeof result.content === "string") {
              state = {
                loading: false, available: true, content: result.content,
                writable: id === "SOUL.md" && result.writable && Boolean(bridge.writeIdentityFile),
                updatedAt: result.updated_at ?? null, reason: null,
              };
            }
          } catch {
            // Other files can still load when this endpoint is unavailable.
          }
        }
        if (!cancelled) setFilesById(previous => ({ ...previous, [id]: state }));
      };
      void load();
    }
    return () => {
      cancelled = true;
    };
  }, [bridge, gateway?.connected, gatewayId, profileName]);

  const handleChangeAvatar = async (dataUrl: string) => {
    if (!gatewayId || !profileName) return;
    setAvatarBusy(true);
    try {
      await submit({
        command: "update_profile_persona",
        gateway_id: gatewayId,
        profile: profileName,
        avatar_data_url: dataUrl,
      });
    } finally {
      setAvatarBusy(false);
    }
  };

  const handleRemoveAvatar = async () => {
    if (!gatewayId || !profileName) return;
    setAvatarBusy(true);
    try {
      await submit({
        command: "update_profile_persona",
        gateway_id: gatewayId,
        profile: profileName,
        avatar_data_url: null,
        clear_avatar: true,
      });
    } finally {
      setAvatarBusy(false);
    }
  };

  const openEditor = (target: EditorTarget, triggerEl: HTMLElement | null) => {
    editorTriggerRef.current = triggerEl;
    setEditorTarget(target);
  };

  const saveSoulFile = async (nextContent: string): Promise<IdentitySaveOutcome> => {
    if (!gatewayId || !profileName) {
      throw new Error("No active gateway profile selected.");
    }
    if (bridge?.writeIdentityFile) {
      const res = await bridge.writeIdentityFile(gatewayId, profileName, "SOUL.md", nextContent);
      if (!res.ok) throw new Error("Gateway did not confirm the SOUL.md update.");
      return { updatedAt: res.updated_at ?? null };
    }
    throw new Error("SOUL.md is unavailable for editing on this gateway.");
  };

  const saveDescription = async (nextDescription: string): Promise<IdentitySaveOutcome> => {
    if (!gatewayId || !profileName) {
      throw new Error("No active gateway profile selected.");
    }
    await submit({
      command: "update_profile_persona",
      gateway_id: gatewayId,
      profile: profileName,
      description: nextDescription,
    });
    return { updatedAt: null };
  };

  const activeFileState =
    editorTarget?.kind === "file" ? filesById[editorTarget.file] : null;

  return (
    <div className="identity-pane" data-testid="identity-pane">
      <div className="identity-scroll" inert={editorTarget !== null}>
        <div className="identity-hero">
          <IdentityAvatarBlock
            avatarSrc={avatarSrc}
            displayName={displayName}
            seed={`${gatewayId ?? conversation.gateway_id}:${profileName ?? conversation.id}`}
            canEdit={canEditProfile}
            busy={avatarBusy}
            onChangeAvatar={handleChangeAvatar}
            onRemoveAvatar={handleRemoveAvatar}
          />
          <h3 className="identity-name">{displayName}</h3>
          <span className="identity-status-line" data-testid="identity-status">
            {statusLabel}
          </span>
        </div>

        <section className="identity-vibe-block" aria-label="Profile description">
          <span className="identity-eyebrow">VIBE</span>
          <p className={descriptionText ? "identity-vibe-text" : "identity-vibe-empty"}>
            {descriptionText || "No profile description set."}
          </p>
          <button
            type="button"
            className="btn identity-edit-btn"
            disabled={!canEditProfile}
            onClick={(event) => openEditor({ kind: "description" }, event.currentTarget)}
          >
            Edit
          </button>
        </section>

        <section className="identity-files-section" aria-label="Identity files">
          <div className="identity-file-grid" data-testid="identity-file-grid">
            {CARD_META.map((meta) => {
              const state = filesById[meta.id];
              const formattedDate = state.available ? formatIdentityDate(state.updatedAt) : null;
              const notice = state.loading
                ? "Loading..."
                : !state.available
                  ? "Not available on this gateway"
                  : state.writable
                    ? "ACCESS WITH CARE"
                    : "READ-ONLY SNAPSHOT";
              const interactive = !state.loading && state.available;

              return (
                <button
                  key={meta.id}
                  type="button"
                  className={
                    interactive
                      ? state.writable
                        ? "identity-file-card"
                        : "identity-file-card readonly"
                      : "identity-file-card unavailable"
                  }
                  disabled={!interactive}
                  data-testid={`identity-card-${meta.id}`}
                  onClick={(event) => {
                    if (!interactive) return;
                    openEditor({ kind: "file", file: meta.id }, event.currentTarget);
                  }}
                >
                  <span className="identity-card-glyph" aria-hidden="true">{meta.icon}</span>
                  <div className="identity-card-body">
                    <strong className="identity-card-label">{meta.id}</strong>
                    <span className="identity-card-notice">{notice}</span>
                  </div>
                  {formattedDate && (
                    <span className="identity-card-date" data-testid={`identity-date-${meta.id}`}>
                      {formattedDate}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </section>
      </div>

      {editorTarget?.kind === "description" && (
        <IdentityEditorOverlay
          key={`description:${gatewayId ?? ""}:${profileName ?? ""}`}
          chipLabel="Profile description"
          initialContent={profile?.description ?? ""}
          readOnly={false}
          placeholder="Describe this profile's role, tone, or focus..."
          onSave={saveDescription}
          onClose={() => setEditorTarget(null)}
        />
      )}

      {editorTarget?.kind === "file" && activeFileState && (
        <IdentityEditorOverlay
          key={`file:${editorTarget.file}:${gatewayId ?? ""}:${profileName ?? ""}`}
          chipLabel={editorTarget.file}
          initialContent={activeFileState.content}
          readOnly={!activeFileState.writable}
          placeholder={`Edit ${editorTarget.file}...`}
          onSave={editorTarget.file === "SOUL.md" && activeFileState.writable ? saveSoulFile : undefined}
          onSaved={(content, updatedAt) => {
            setFilesById((prev) => ({
              ...prev,
              [editorTarget.file]: {
                ...prev[editorTarget.file],
                content,
                updatedAt,
              },
            }));
          }}
          onClose={() => setEditorTarget(null)}
        />
      )}
    </div>
  );
}
