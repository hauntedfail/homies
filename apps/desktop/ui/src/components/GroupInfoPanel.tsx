import { useEffect, useState } from "react";
import type {
  CoreCommand,
  GatewayView,
  UnifiedConversationSummary,
} from "../types/core";
import { resolveConversationAvatar, resolveProfileAvatar } from "../utils/avatars";
import { Avatar } from "./Avatar";

interface GroupInfoPanelProps {
  conversation: UnifiedConversationSummary;
  gateways: GatewayView[];
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function GroupInfoPanel({
  conversation,
  gateways,
  onDispatch,
}: GroupInfoPanelProps) {
  const [renameText, setRenameText] = useState(conversation.title);
  const [editingMember, setEditingMember] = useState<string | null>(null);
  const [takesPart, setTakesPart] = useState("always");
  const [toolsTier, setToolsTier] = useState("look");
  const [dailyLimit, setDailyLimit] = useState("40");
  const [armedDisband, setArmedDisband] = useState(false);

  useEffect(() => {
    setRenameText(conversation.title);
    setEditingMember(null);
    setArmedDisband(false);
  }, [conversation.id, conversation.title]);

  const roomId = conversation.room_id ?? "";
  const isHost = conversation.transport === "host_rpc";
  const groupAvatar = resolveConversationAvatar(conversation, gateways);

  return (
    <div className="console-scroll">
      <div className="agent-section first">
        <span className="section-heading">Group Overview</span>
        <div className="agent-card">
          <div className="row" style={{ gap: 10 }}>
            <Avatar
              name={conversation.title}
              seed={conversation.room_id || conversation.id}
              size="md"
              variant="group"
              memberAvatars={groupAvatar.memberAvatars}
            />
            <div className="stack" style={{ gap: 2, minWidth: 0, flex: 1 }}>
              <div className="row-between">
                <strong>{conversation.title}</strong>
                <span className="status-tag accent">
                  {isHost ? "HOST RPC" : "BRIDGE COPY"}
                </span>
              </div>
              <span className="meta-text">
                Room ID: {roomId} · {conversation.is_own_fleet ? "Own Fleet" : "Cross-Owner"}
              </span>
            </div>
          </div>
          <div className="row-wrap">
            {conversation.gateway_labels.map((g) => (
              <span key={g} className="status-tag">
                {g}
              </span>
            ))}
          </div>
          {isHost && (
            <div className="row" style={{ gap: 6 }}>
              <input
                aria-label="Group name"
                className="input"
                value={renameText}
                onChange={(e) => setRenameText(e.target.value)}
              />
              <button
                type="button"
                className="btn"
                disabled={!renameText.trim() || renameText.trim() === conversation.title}
                onClick={() =>
                  void onDispatch({
                    command: "rename_group",
                    room_id: roomId,
                    name: renameText.trim(),
                  })
                }
              >
                Rename
              </button>
            </div>
          )}
        </div>
      </div>

      <div className="agent-section">
        <span className="section-heading">
          Members ({conversation.members.length})
        </span>
        {conversation.members.map((m) => {
          const editing = editingMember === m.member_id;
          const memberAvatar = resolveProfileAvatar(gateways, m.gateway_id, m.profile);
          return (
            <div key={m.member_id} className="agent-card">
              <div className="row-between">
                <div className="row" style={{ gap: 8, minWidth: 0 }}>
                  <Avatar
                    src={memberAvatar}
                    name={m.display_name}
                    seed={`${m.gateway_id ?? "peer"}:${m.profile ?? m.handle}`}
                    size="sm"
                    presence={
                      m.activity_status === "waiting"
                        ? "waiting"
                        : m.activity_status && m.activity_status !== "idle"
                          ? "working"
                          : "none"
                    }
                  />
                  <div className="stack" style={{ gap: 2, minWidth: 0 }}>
                    <strong>
                      {m.display_name} (@{m.handle})
                    </strong>
                    <span className="meta-text">
                      {m.gateway_label ?? "Remote"} · {m.profile ?? "default"}
                    </span>
                  </div>
                </div>
                <div className="row" style={{ gap: 4 }}>
                  <span className="status-tag">
                    {m.is_host_member ? "HOST" : "PEER"}
                  </span>
                  {m.gateway_id && (
                    <button
                      type="button"
                      className="btn-subtle-action"
                      onClick={() => {
                        if (editing) {
                          setEditingMember(null);
                        } else {
                          setEditingMember(m.member_id);
                          setTakesPart(m.takes_part ?? "always");
                          setToolsTier(m.tools_tier ?? "look");
                          setDailyLimit(String(m.daily_limit ?? 40));
                        }
                      }}
                    >
                      {editing ? "Close" : "Rules"}
                    </button>
                  )}
                </div>
              </div>

              {editing && m.gateway_id && (
                <div className="stack" style={{ gap: 6 }}>
                  <div className="row" style={{ gap: 6 }}>
                    <select
                      aria-label="Participation mode"
                      className="select"
                      value={takesPart}
                      onChange={(e) => setTakesPart(e.target.value)}
                    >
                      <option value="always">Always replies</option>
                      <option value="asked">Only when @mentioned</option>
                      <option value="listens">Listen only</option>
                    </select>
                    <select
                      aria-label="Tool tier"
                      className="select"
                      value={toolsTier}
                      onChange={(e) => setToolsTier(e.target.value)}
                    >
                      <option value="talk">Talk only</option>
                      <option value="look">Web & Vision</option>
                      <option value="data">Look + Free/Busy</option>
                      <option value="custom">Custom</option>
                    </select>
                  </div>
                  <div className="row-between">
                    <input
                      aria-label="Daily turn limit"
                      className="input"
                      style={{ width: 90 }}
                      value={dailyLimit}
                      onChange={(e) => setDailyLimit(e.target.value)}
                    />
                    <button
                      type="button"
                      className="btn btn-accent"
                      onClick={() => {
                        void onDispatch({
                          command: "update_room_member_choices",
                          gateway_id: m.gateway_id!,
                          room_id: roomId,
                          profile: m.profile ?? undefined,
                          choices: {
                            takes_part: takesPart,
                            tools: toolsTier,
                            daily_limit: Number(dailyLimit) || 40,
                          },
                        });
                        setEditingMember(null);
                      }}
                    >
                      Save Rules
                    </button>
                  </div>
                </div>
              )}
            </div>
          );
        })}
      </div>

      <div className="agent-section">
        <span className="section-heading">Room Lifecycle</span>
        <div className="row-wrap">
          {isHost ? (
            <button
              type="button"
              className="btn btn-danger"
              onClick={() => {
                if (!armedDisband) {
                  setArmedDisband(true);
                  return;
                }
                setArmedDisband(false);
                void onDispatch({ command: "disband_group", room_id: roomId });
              }}
            >
              {armedDisband ? "Confirm Disband Group" : "Disband Group"}
            </button>
          ) : (
            <button
              type="button"
              className="btn btn-danger"
              onClick={() => {
                const gw = gateways.find((g) => g.gateway_id === conversation.gateway_id);
                const linkId = gw?.links[0]?.id ?? "";
                void onDispatch({
                  command: "leave_group",
                  gateway_id: conversation.gateway_id,
                  link_id: linkId,
                  room_id: roomId,
                });
              }}
            >
              Leave Group
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
