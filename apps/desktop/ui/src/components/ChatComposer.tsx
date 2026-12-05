import { useEffect, useState, type KeyboardEvent } from "react";
import type { Dispatch, DispatchWithResult } from "../state/planes";
import type { ComposerContext } from "../state/useHomiesStore";
import { useImeGuard } from "../state/useImeGuard";
import { SecretMediaIngest } from "./SecretMediaIngest";

interface ChatComposerProps {
  chatId: number;
  messageThreadId: number;
  isSecretChat: boolean;
  context: ComposerContext;
  onClearContext: () => void;
  onDispatch: Dispatch;
  onSubmitCommand: DispatchWithResult;
}

const SLASH_COMMANDS = [
  { cmd: "/status", desc: "Query current bot or pipeline status" },
  { cmd: "/deploy", desc: "Trigger deployment check in active thread" },
  { cmd: "/verify", desc: "Verify key or bundle integrity" },
  { cmd: "/help", desc: "List available commands" },
];

export function ChatComposer({
  chatId,
  messageThreadId,
  isSecretChat,
  context,
  onClearContext,
  onDispatch,
  onSubmitCommand,
}: ChatComposerProps) {
  const [text, setText] = useState("");
  const [scheduleEnabled, setScheduleEnabled] = useState(false);
  const [scheduleMinutes, setScheduleMinutes] = useState("15");
  const ime = useImeGuard();

  useEffect(() => {
    if (context.editTarget?.content.kind === "text") {
      setText(context.editTarget.content.text.text);
    }
  }, [context.editTarget]);

  const showSlashMenu = text.startsWith("/") && !/\s/.test(text);
  const filteredCommands = showSlashMenu
    ? SLASH_COMMANDS.filter((item) => item.cmd.startsWith(text.toLowerCase()))
    : [];

  const submitMessage = async () => {
    const trimmed = text.trim();
    if (!trimmed) return;

    let ok: boolean;
    if (context.editTarget) {
      ok = await onSubmitCommand({
        command: "edit_message",
        chat_id: chatId,
        message_id: context.editTarget.id,
        text: trimmed,
        entities: [],
      });
    } else {
      const mins = Number(scheduleMinutes);
      const scheduleDate =
        scheduleEnabled && Number.isFinite(mins) && mins > 0
          ? Math.floor(Date.now() / 1000) + Math.floor(mins * 60)
          : null;

      ok = await onSubmitCommand({
        command: "send_text",
        chat_id: chatId,
        text: trimmed,
        entities: [],
        reply_to_message_id: context.replyTo?.id ?? null,
        message_thread_id: messageThreadId,
        schedule_date: scheduleDate,
      });
    }

    // Keep the typed text when the engine rejected the command so nothing is lost.
    if (!ok) return;
    setText("");
    onClearContext();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    // Covers composition start/end tracking, e.nativeEvent.isComposing, and e.keyCode === 229.
    if (ime.isImeKeyEvent(e)) {
      return;
    }

    if (e.key === "Tab" && filteredCommands.length > 0) {
      e.preventDefault();
      setText(`${filteredCommands[0].cmd} `);
      return;
    }

    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void submitMessage();
    }
  };

  const cancelContext = () => {
    if (context.editTarget) setText("");
    onClearContext();
  };

  return (
    <div className="composer-bar">
      {filteredCommands.length > 0 && (
        <div className="slash-popover" role="listbox" aria-label="Slash commands">
          {filteredCommands.map((item) => (
            <button
              key={item.cmd}
              type="button"
              role="option"
              aria-selected={false}
              className="palette-item"
              onClick={() => setText(`${item.cmd} `)}
            >
              <strong>{item.cmd}</strong>
              <span className="pane-subtitle">{item.desc}</span>
            </button>
          ))}
        </div>
      )}

      {(context.replyTo || context.editTarget) && (
        <div className="row-between msg-reply-bar">
          <span>
            {context.editTarget
              ? `Editing message #${context.editTarget.id}`
              : `Replying to message #${context.replyTo?.id}`}
          </span>
          <button type="button" className="btn btn-ghost" onClick={cancelContext}>
            Cancel
          </button>
        </div>
      )}

      <div className="row" style={{ alignItems: "flex-end" }}>
        <textarea
          aria-label="Message composer"
          className="textarea"
          rows={2}
          placeholder={
            isSecretChat
              ? "Write an end-to-end encrypted message (Enter to send, Shift+Enter newline)..."
              : "Write a message or type / for commands..."
          }
          value={text}
          onChange={(e) => setText(e.target.value)}
          onCompositionStart={ime.compositionProps.onCompositionStart}
          onCompositionEnd={ime.compositionProps.onCompositionEnd}
          onKeyDown={handleKeyDown}
        />
        <button type="button" className="btn btn-accent" onClick={() => void submitMessage()}>
          {context.editTarget ? "Save" : "Send"}
        </button>
      </div>

      <div className="row-between">
        <div className="row-wrap">
          <label className="row" style={{ fontSize: 12 }}>
            <input
              type="checkbox"
              checked={scheduleEnabled}
              onChange={(e) => setScheduleEnabled(e.target.checked)}
            />
            <span className="pane-subtitle">Schedule (+min)</span>
          </label>
          {scheduleEnabled && (
            <input
              aria-label="Schedule delay minutes"
              className="input"
              style={{ width: 64, padding: "3px 6px" }}
              value={scheduleMinutes}
              onChange={(e) => setScheduleMinutes(e.target.value)}
            />
          )}
          {isSecretChat && <SecretMediaIngest chatId={chatId} onDispatch={onDispatch} />}
        </div>
        <span className="pane-subtitle">
          {messageThreadId > 0 ? `Thread #${messageThreadId}` : "Enter sends, Shift+Enter newline"}
        </span>
      </div>
    </div>
  );
}
