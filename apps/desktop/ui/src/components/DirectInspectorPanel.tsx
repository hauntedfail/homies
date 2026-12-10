import type {
  CoreCommand,
  GatewayView,
  SubagentInfo,
  UnifiedConversationSummary,
} from "../types/core";
import { resolveProfileAvatar } from "../utils/avatars";
import { IconEdit } from "./ActionIcons";
import { Avatar } from "./Avatar";

interface DirectInspectorPanelProps {
  conversation: UnifiedConversationSummary;
  gateway: GatewayView | null;
  subagents: SubagentInfo[];
  subagentTail: { gatewayId: string; subagentId: string; tail: unknown } | null;
  onEditPersona?: (gatewayId: string, profile: string) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function DirectInspectorPanel({
  conversation,
  gateway,
  subagents,
  subagentTail,
  onEditPersona,
  onDispatch,
}: DirectInspectorPanelProps) {
  const profileName = conversation.profile ?? "default";
  const profileInfo = gateway?.profiles.find((p) => p.name === profileName) ?? null;
  const avatarSrc = resolveProfileAvatar(
    gateway ? [gateway] : [],
    conversation.gateway_id,
    profileName,
  );

  return (
    <div className="console-scroll">
      <div className="agent-section first">
        <span className="section-heading">Agent Profile</span>
        <div className="agent-card">
          <div className="row" style={{ gap: 10 }}>
            <Avatar
              src={avatarSrc}
              name={profileInfo?.display_name ?? conversation.title}
              seed={`${conversation.gateway_id}:${profileName}`}
              size="lg"
              presence={
                conversation.working
                  ? "working"
                  : conversation.blocked
                    ? "waiting"
                    : gateway?.connected
                      ? "online"
                      : "offline"
              }
            />
            <div className="stack" style={{ gap: 2, minWidth: 0, flex: 1 }}>
              <strong>{profileInfo?.display_name ?? conversation.title}</strong>
              <span className="meta-text">
                {gateway?.display_name ?? conversation.gateway_id} · {profileName}
                {profileInfo?.bot_title ? ` · ${profileInfo.bot_title}` : ""}
              </span>
              {profileInfo?.description && (
                <span className="pane-subtitle">{profileInfo.description}</span>
              )}
            </div>
          </div>
          {onEditPersona && (
            <button
              type="button"
              className="btn"
              onClick={() => onEditPersona(conversation.gateway_id, profileName)}
            >
              <IconEdit size={13} />
              <span>Edit Persona</span>
            </button>
          )}
        </div>
      </div>

      <div className="agent-section">
        <span className="section-heading">Session Details</span>
        <div className="agent-card">
          <div className="row-between">
            <strong>{gateway?.display_name ?? conversation.gateway_id}</strong>
            <span className={gateway?.connected ? "status-tag ok" : "status-tag warn"}>
              {gateway?.connected ? "LIVE" : "OFFLINE"}
            </span>
          </div>
          <span className="meta-text">Session: {conversation.session_id}</span>
          {gateway?.server_version && (
            <span className="meta-text">Gateway v{gateway.server_version}</span>
          )}
          {gateway?.authenticated_user && (
            <span className="meta-text">User: {gateway.authenticated_user}</span>
          )}
        </div>
      </div>

      <div className="agent-section">
        <div className="row-between">
          <span className="section-heading">Subagents ({subagents.length})</span>
          <button
            type="button"
            className="btn-subtle-action"
            onClick={() =>
              void onDispatch({
                command: "list_subagents",
                gateway_id: conversation.gateway_id,
              })
            }
          >
            Refresh
          </button>
        </div>

        {subagents.map((sub) => (
          <div key={sub.id} className="agent-card">
            <div className="row-between">
              <strong>{sub.role ?? sub.id}</strong>
              <span className="status-tag accent">{sub.status ?? "active"}</span>
            </div>
            <button
              type="button"
              className="btn"
              onClick={() =>
                void onDispatch({
                  command: "tail_subagent",
                  gateway_id: conversation.gateway_id,
                  subagent_id: sub.id,
                })
              }
            >
              Tail Output
            </button>
          </div>
        ))}

        {subagentTail && subagentTail.gatewayId === conversation.gateway_id && (
          <pre className="pre-code-block">
            <span className="pre-code-lang">Subagent {subagentTail.subagentId}</span>
            <code>{JSON.stringify(subagentTail.tail, null, 2)}</code>
          </pre>
        )}
      </div>
    </div>
  );
}
