import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useComposerAttachments } from "../state/useComposerAttachments";
import { useImeGuard } from "../state/useImeGuard";
import type {
  ComposerAttachment,
  GatewayView,
  UnifiedConversationSummary,
  UnifiedMessage,
} from "../types/core";
import { ComposerAttachments, ComposerAttachButton } from "./ComposerAttachments";
import { ComposerControls } from "./ComposerControls";
import { IconArrowUp, IconClose, IconStop } from "./Icons";

interface ChatComposerProps {
  conversation: UnifiedConversationSummary | null;
  gateways?: GatewayView[];
  replyTarget: UnifiedMessage | null;
  overlayActive?: boolean;
  onClearReply: () => void;
  onConfigureSession?: (cfg: {
    model?: string;
    provider?: string;
    reasoningEffort?: string;
  }) => Promise<void>;
  onSend: (
    text: string,
    threadId?: string,
    model?: string,
    reasoningEffort?: string,
    attachments?: ComposerAttachment[],
  ) => Promise<void>;
  onStop: () => Promise<void>;
  onDraftChange: (text: string) => void;
}

const SLASH_COMMANDS = [
  { cmd: "/status", desc: "Inspect active session & workspace status" },
  { cmd: "/compact", desc: "Summarize context to free tokens" },
  { cmd: "/diff", desc: "Review uncommitted workspace changes" },
  { cmd: "/model", desc: "Check or switch active model" },
];

export function ChatComposer({
  conversation,
  gateways = [],
  replyTarget,
  overlayActive = false,
  onClearReply,
  onConfigureSession,
  onSend,
  onStop,
  onDraftChange,
}: ChatComposerProps) {
  const [text, setText] = useState(conversation?.draft_text ?? "");
  const [selectedModel, setSelectedModel] = useState(conversation?.model ?? "");
  const [selectedProvider, setSelectedProvider] = useState(conversation?.provider ?? "");
  const [selectedEffort, setSelectedEffort] = useState(conversation?.reasoning_effort ?? "");
  const [sending, setSending] = useState(false);
  const [activeSuggestion, setActiveSuggestion] = useState(0);
  const [popoverDismissed, setPopoverDismissed] = useState(false);
  const ime = useImeGuard();
  const prevConvId = useRef<string | null>(conversation?.id ?? null);
  const composerRef = useRef<HTMLDivElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const {
    attachments,
    attachmentError,
    fileInputRef,
    handleFileChange,
    removeAttachment,
    clearAttachments,
  } = useComposerAttachments();

  const activeGateway = conversation
    ? (gateways.find((g) => g.gateway_id === conversation.gateway_id) ?? null)
    : null;

  useEffect(() => {
    if (prevConvId.current !== (conversation?.id ?? null)) {
      prevConvId.current = conversation?.id ?? null;
      setText(conversation?.draft_text ?? "");
      setSelectedModel(conversation?.model ?? "");
      setSelectedProvider(conversation?.provider ?? "");
      setSelectedEffort(conversation?.reasoning_effort ?? "");
      setActiveSuggestion(0);
      setPopoverDismissed(false);
      clearAttachments();
      if (conversation && !overlayActive) {
        textareaRef.current?.focus();
      }
    }
  }, [conversation, overlayActive]);

  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 160)}px`;
  }, [text]);

  const mentionMatch =
    conversation?.kind === "group" ? text.match(/(?:^|\s)@([A-Za-z0-9._-]*)$/) : null;
  const slashMatch =
    conversation?.kind === "direct" && text.startsWith("/") && !text.includes(" ")
      ? text.slice(1).toLowerCase()
      : null;

  const mentionCandidates =
    !popoverDismissed && mentionMatch
      ? [
          { handle: "all", label: "All group members", gateway: "fleet" },
          ...conversation!.members.map((m) => ({
            handle: m.handle,
            label: m.display_name,
            gateway: m.gateway_label ?? "",
          })),
        ].filter((item) => item.handle.toLowerCase().includes(mentionMatch[1].toLowerCase()))
      : [];

  const slashCandidates =
    !popoverDismissed && slashMatch !== null
      ? SLASH_COMMANDS.filter((s) => s.cmd.slice(1).includes(slashMatch))
      : [];

  const hasPopover = mentionCandidates.length > 0 || slashCandidates.length > 0;

  useEffect(() => {
    if (!hasPopover) return;
    const onPointerDown = (e: MouseEvent) => {
      if (composerRef.current && !composerRef.current.contains(e.target as Node)) {
        setPopoverDismissed(true);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    return () => document.removeEventListener("mousedown", onPointerDown);
  }, [hasPopover]);

  const applyMention = (handle: string) => {
    if (!mentionMatch) return;
    const prefixEnd = text.length - mentionMatch[1].length;
    const updated = `${text.slice(0, prefixEnd)}${handle} `;
    setText(updated);
    onDraftChange(updated);
    setActiveSuggestion(0);
    setPopoverDismissed(false);
    textareaRef.current?.focus();
  };

  const applySlash = (cmd: string) => {
    const updated = `${cmd} `;
    setText(updated);
    onDraftChange(updated);
    setActiveSuggestion(0);
    setPopoverDismissed(false);
    textareaRef.current?.focus();
  };

  const submitMessage = async () => {
    const clean = text.trim();
    if ((!clean && attachments.length === 0) || !conversation || sending) return;
    setSending(true);
    try {
      await onSend(
        clean,
        replyTarget?.thread_id ?? undefined,
        selectedModel || undefined,
        selectedEffort || undefined,
        attachments.length > 0 ? attachments : undefined,
      );
      setText("");
      clearAttachments();
      setPopoverDismissed(false);
      onClearReply();
    } finally {
      setSending(false);
    }
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (ime.isImeKeyEvent(e)) return;

    if (hasPopover && e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setPopoverDismissed(true);
      return;
    }

    if (mentionCandidates.length > 0) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveSuggestion((i) => (i + 1) % mentionCandidates.length);
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveSuggestion((i) => (i - 1 + mentionCandidates.length) % mentionCandidates.length);
        return;
      }
      if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey)) {
        e.preventDefault();
        const picked = mentionCandidates[activeSuggestion] ?? mentionCandidates[0];
        if (picked) applyMention(picked.handle);
        return;
      }
    }

    if (slashCandidates.length > 0 && e.key === "Tab") {
      e.preventDefault();
      const picked = slashCandidates[activeSuggestion] ?? slashCandidates[0];
      if (picked) applySlash(picked.cmd);
      return;
    }

    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void submitMessage();
    }
  };

  const placeholder = !conversation
    ? "Select a conversation"
    : conversation.kind === "group"
      ? `Message ${conversation.title} (type @ to mention a bot)...`
      : `Message ${conversation.title} (/ for commands)...`;

  const isDirect = conversation?.kind === "direct";

  return (
    <div
      ref={composerRef}
      className={isDirect ? "composer-island" : "composer-island compact"}
      data-glass-island="composer"
      data-glass-layer="2"
      data-glass-variant="composer"
      data-glass-interactive="true"
    >
      <ComposerAttachments
        attachments={attachments}
        error={attachmentError}
        fileInputRef={fileInputRef}
        onChange={handleFileChange}
        onRemove={removeAttachment}
      />
      {mentionCandidates.length > 0 && (
        <div
          className="slash-popover"
          role="listbox"
          aria-label="Mention bot suggestions"
          data-glass-island="composer-popover"
          data-glass-layer="3"
          data-glass-variant="overlay"
        >
          {mentionCandidates.map((cand, idx) => (
            <button
              key={cand.handle}
              type="button"
              className={idx === activeSuggestion ? "palette-item selected" : "palette-item"}
              onMouseEnter={() => setActiveSuggestion(idx)}
              onClick={() => applyMention(cand.handle)}
            >
              <span className="palette-item-label">
                <strong>@{cand.handle}</strong> · {cand.label}
              </span>
              {cand.gateway && <span className="badge">{cand.gateway}</span>}
            </button>
          ))}
        </div>
      )}

      {slashCandidates.length > 0 && (
        <div
          className="slash-popover"
          role="listbox"
          aria-label="Slash command suggestions"
          data-glass-island="composer-popover"
          data-glass-layer="3"
          data-glass-variant="overlay"
        >
          {slashCandidates.map((item, idx) => (
            <button
              key={item.cmd}
              type="button"
              className={idx === activeSuggestion ? "palette-item selected" : "palette-item"}
              onMouseEnter={() => setActiveSuggestion(idx)}
              onClick={() => applySlash(item.cmd)}
            >
              <span className="palette-item-label">
                <strong>{item.cmd}</strong>
              </span>
              <span className="pane-subtitle palette-item-hint">{item.desc}</span>
            </button>
          ))}
        </div>
      )}

      {replyTarget && (
        <div className="msg-reply-bar">
          <div className="row-between">
            <span className="msg-reply-author">
              Replying to {replyTarget.sender_name}
            </span>
            <button
              type="button"
              className="icon-btn"
              style={{ width: 20, height: 20 }}
              aria-label="Cancel reply"
              onClick={onClearReply}
            >
              <IconClose size={12} />
            </button>
          </div>
          <span className="msg-reply-snippet">{replyTarget.text}</span>
        </div>
      )}

      <div className="composer-input-row">
        <ComposerAttachButton
          onClick={() => fileInputRef.current?.click()}
          disabled={!conversation || sending}
        />
        <div className="composer-pill">
          <textarea
            ref={textareaRef}
            aria-label="Message composer"
            className="composer-textarea"
            rows={1}
            disabled={!conversation}
            placeholder={placeholder}
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              setPopoverDismissed(false);
              onDraftChange(e.target.value);
            }}
            onKeyDown={handleKeyDown}
            {...ime.compositionProps}
          />
        </div>

        {!isDirect && (
          <div className="composer-inline-actions">
            {conversation?.working && (
              <button
                type="button"
                className="icon-btn"
                title="Stop active turn"
                aria-label="Stop"
                onClick={() => void onStop()}
              >
                <IconStop size={14} />
              </button>
            )}
            <button
              type="button"
              className={
                text.trim() || attachments.length > 0
                  ? "icon-btn composer-send-btn ready"
                  : "icon-btn composer-send-btn"
              }
              disabled={
                !conversation || (!text.trim() && attachments.length === 0) || sending
              }
              aria-label="Send message"
              onClick={() => void submitMessage()}
            >
              <IconArrowUp size={15} />
            </button>
          </div>
        )}
      </div>

      {isDirect && (
        <div className="composer-footer">
          <ComposerControls
            conversation={conversation}
            gateway={activeGateway}
            model={selectedModel}
            provider={selectedProvider}
            effort={selectedEffort}
            disabled={!conversation || sending}
            onSelectModel={(nextModel, nextProvider) => {
              setSelectedModel(nextModel);
              setSelectedProvider(nextProvider);
              void onConfigureSession?.({ model: nextModel, provider: nextProvider });
            }}
            onSelectEffort={(nextEffort) => {
              setSelectedEffort(nextEffort);
              void onConfigureSession?.({ reasoningEffort: nextEffort });
            }}
          />
          <div className="composer-inline-actions">
            <span className="composer-shortcut-hint" aria-hidden="true">
              ↵ Send
            </span>
            {conversation?.working && (
              <button
                type="button"
                className="icon-btn"
                title="Stop active turn"
                aria-label="Stop"
                onClick={() => void onStop()}
              >
                <IconStop size={14} />
              </button>
            )}
            <button
              type="button"
              className={
                text.trim() || attachments.length > 0
                  ? "icon-btn composer-send-btn ready"
                  : "icon-btn composer-send-btn"
              }
              disabled={
                !conversation || (!text.trim() && attachments.length === 0) || sending
              }
              aria-label="Send message"
              onClick={() => void submitMessage()}
            >
              <IconArrowUp size={15} />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
