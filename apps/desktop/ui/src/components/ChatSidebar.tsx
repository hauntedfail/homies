import { useState, type FormEvent } from "react";
import type { ChatList, ChatSummary, CoreCommand, TopicView } from "../types/core";

interface ChatSidebarProps {
  chats: ChatSummary[];
  selectedList: ChatList;
  openChatId: number | null;
  topicsByChat: Record<string, TopicView[]>;
  activeTopicId: number;
  degradedBotChats: number[];
  onSelectTopic: (chatId: number, threadId: number) => void;
  onOpenPalette: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

function matchesFolder(chat: ChatSummary, list: ChatList): boolean {
  if (list.kind === "archive") return chat.is_archived;
  if (list.kind === "main") return !chat.is_archived;
  const targetId = list.folder_id ?? list.chat_folder_id;
  return chat.positions.some(
    (p) =>
      p.list.kind === "folder" &&
      (p.list.folder_id ?? p.list.chat_folder_id) === targetId,
  );
}

export function ChatSidebar({
  chats,
  selectedList,
  openChatId,
  topicsByChat,
  activeTopicId,
  degradedBotChats,
  onSelectTopic,
  onOpenPalette,
  onDispatch,
}: ChatSidebarProps) {
  const [filter, setFilter] = useState("");
  const [newTopicName, setNewTopicName] = useState("");
  const [editingTopicId, setEditingTopicId] = useState<number | null>(null);
  const [editTopicName, setEditTopicName] = useState("");

  const visibleChats = chats
    .filter((c) => matchesFolder(c, selectedList))
    .filter((c) => c.title.toLowerCase().includes(filter.trim().toLowerCase()));

  const activeChat = chats.find((c) => c.id === openChatId) ?? null;
  const activeTopics = activeChat ? (topicsByChat[String(activeChat.id)] ?? []) : [];
  const isDegradedBot = activeChat ? degradedBotChats.includes(activeChat.id) : false;

  const handleCreateTopic = async (e: FormEvent) => {
    e.preventDefault();
    if (!activeChat || !newTopicName.trim()) return;
    await onDispatch({
      command: "create_forum_topic",
      chat_id: activeChat.id,
      name: newTopicName.trim(),
    });
    setNewTopicName("");
  };

  const handleRenameTopic = async (threadId: number) => {
    if (!activeChat || !editTopicName.trim()) return;
    await onDispatch({
      command: "edit_forum_topic",
      chat_id: activeChat.id,
      message_thread_id: threadId,
      name: editTopicName.trim(),
    });
    setEditingTopicId(null);
    setEditTopicName("");
  };

  return (
    <section className="glass-pane" aria-label="Chats and Topics">
      <div className="pane-header">
        <h2 className="pane-title">Chats</h2>
        <button type="button" className="btn" onClick={onOpenPalette}>
          Cmd/Ctrl+K
        </button>
      </div>

      <div style={{ padding: "8px 10px 4px" }}>
        <input
          aria-label="Filter chats"
          className="input"
          placeholder="Filter conversations..."
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        />
      </div>

      <nav className="scroll-region" aria-label="Chat list">
        {visibleChats.map((chat) => (
          <button
            key={chat.id}
            type="button"
            aria-current={chat.id === openChatId ? "true" : undefined}
            className={chat.id === openChatId ? "chat-row active" : "chat-row"}
            onClick={() => void onDispatch({ command: "open_chat", chat_id: chat.id })}
          >
            <div className="row-between">
              <div className="row">
                {chat.is_secret && <span className="badge badge-accent">[E2EE]</span>}
                {chat.chat_type.kind === "supergroup" && chat.chat_type.is_channel && (
                  <span className="badge">CH</span>
                )}
                {chat.view_as_topics && <span className="badge">TOPICS</span>}
                <span className="chat-row-title">{chat.title}</span>
              </div>
              <div className="row">
                {chat.is_pinned && <span className="badge">PIN</span>}
                {chat.mute_for > 0 && <span className="badge">MUTE</span>}
                {chat.unread_count > 0 && (
                  <span className="badge badge-accent">{chat.unread_count}</span>
                )}
              </div>
            </div>
            <div className="chat-row-preview">
              {chat.draft_text ? `Draft: ${chat.draft_text}` : (chat.last_message_preview ?? "No messages")}
            </div>
          </button>
        ))}
        {visibleChats.length === 0 && (
          <span className="pane-subtitle">No conversations in this list.</span>
        )}
      </nav>

      {activeChat && activeChat.view_as_topics && (
        <div className="topic-panel" aria-label="Forum and Bot Topics">
          <div className="row-between">
            <strong style={{ fontSize: 12 }}>Topics: {activeChat.title}</strong>
            <span className="badge">{activeTopics.length}</span>
          </div>

          {isDegradedBot && (
            <div className="banner-alert banner-warn" role="status">
              <span>
                Bot topic routing degraded (BOT_TOPIC_WRONG_HOME). Operating safely in flat chat mode.
              </span>
            </div>
          )}

          <div className="stack">
            {activeTopics
              .filter((t) => !t.is_deleted)
              .map((topic) => (
                <div
                  key={topic.message_thread_id}
                  className={activeTopicId === topic.message_thread_id ? "topic-item active" : "topic-item"}
                >
                  {editingTopicId === topic.message_thread_id ? (
                    <div className="row" style={{ flex: 1 }}>
                      <input
                        className="input"
                        style={{ padding: "3px 6px", fontSize: 12 }}
                        value={editTopicName}
                        onChange={(e) => setEditTopicName(e.target.value)}
                      />
                      <button
                        type="button"
                        className="btn btn-accent"
                        onClick={() => void handleRenameTopic(topic.message_thread_id)}
                      >
                        Save
                      </button>
                    </div>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="btn btn-ghost"
                        style={{ padding: "2px 4px", flex: 1, textAlign: "left" }}
                        onClick={() => onSelectTopic(activeChat.id, topic.message_thread_id)}
                      >
                        {topic.name} {topic.is_general ? "[General]" : ""}{" "}
                        {topic.is_closed ? "[Closed]" : ""}
                      </button>
                      <div className="row">
                        <button
                          type="button"
                          className="msg-action-btn"
                          aria-label={`Rename topic ${topic.name}`}
                          onClick={() => {
                            setEditingTopicId(topic.message_thread_id);
                            setEditTopicName(topic.name);
                          }}
                        >
                          Rename
                        </button>
                        <button
                          type="button"
                          className="msg-action-btn"
                          aria-label={`${topic.is_closed ? "Reopen" : "Close"} topic ${topic.name}`}
                          onClick={() =>
                            void onDispatch({
                              command: "toggle_topic_closed",
                              chat_id: activeChat.id,
                              message_thread_id: topic.message_thread_id,
                              is_closed: !topic.is_closed,
                            })
                          }
                        >
                          {topic.is_closed ? "Reopen" : "Close"}
                        </button>
                        {!topic.is_general && topic.message_thread_id !== 1 && (
                          <button
                            type="button"
                            className="msg-action-btn"
                            aria-label={`Delete topic ${topic.name}`}
                            onClick={() =>
                              void onDispatch({
                                command: "delete_forum_topic",
                                chat_id: activeChat.id,
                                message_thread_id: topic.message_thread_id,
                              })
                            }
                          >
                            Del
                          </button>
                        )}
                      </div>
                    </>
                  )}
                </div>
              ))}
          </div>

          <form className="row" onSubmit={handleCreateTopic}>
            <input
              aria-label="New topic name"
              className="input"
              style={{ padding: "5px 8px", fontSize: 12 }}
              placeholder="New topic..."
              value={newTopicName}
              onChange={(e) => setNewTopicName(e.target.value)}
            />
            <button type="submit" className="btn btn-accent">
              Add
            </button>
          </form>
        </div>
      )}
    </section>
  );
}
