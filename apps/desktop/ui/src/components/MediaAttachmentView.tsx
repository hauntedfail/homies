import { useEffect, useMemo, useRef, useState } from "react";
import type { LightboxMedia } from "../state/useHomiesStore";
import type { CoreCommand, MediaFileView, MessageContent } from "../types/core";
import { FormattedTextView } from "./FormattedTextView";
import { IconDownload, IconFile, IconLock, IconPause, IconPlay } from "./Icons";

interface MediaAttachmentViewProps {
  chatId: number;
  content: Extract<
    MessageContent,
    { kind: "photo" | "video" | "animation" | "voice_note" | "audio" | "document" | "sticker" }
  >;
  isSecretChat: boolean;
  mediaFile?: MediaFileView | null;
  resolveMediaUrl: (localPath: string) => Promise<string>;
  readSecretMedia: (chatId: number, mediaId: string, mimeType: string) => Promise<string>;
  onOpenLightbox: (media: LightboxMedia) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatDuration(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

function formatDocumentType(mimeType: string, fileName: string): string {
  const dot = fileName.lastIndexOf(".");
  if (dot > 0 && dot < fileName.length - 1) {
    return fileName.slice(dot + 1).toUpperCase();
  }
  if (!mimeType || mimeType === "application/octet-stream") return "FILE";
  const slash = mimeType.indexOf("/");
  return (slash >= 0 ? mimeType.slice(slash + 1) : mimeType).toUpperCase();
}

const WAVEFORM_BAR_COUNT = 40;

function parseWaveformBars(raw: string): number[] {
  const bars: number[] = [];
  for (let i = 0; i < WAVEFORM_BAR_COUNT; i++) {
    const ch = raw.charCodeAt(i % Math.max(1, raw.length)) || 48;
    bars.push(24 + ((ch * 17 + i * 11) % 68));
  }
  return bars;
}

export function MediaAttachmentView({
  chatId,
  content,
  isSecretChat,
  mediaFile,
  resolveMediaUrl,
  readSecretMedia,
  onOpenLightbox,
  onDispatch,
}: MediaAttachmentViewProps) {
  const [resolvedUrl, setResolvedUrl] = useState<string | null>(null);
  const [spoilerRevealed, setSpoilerRevealed] = useState(false);
  const [playing, setPlaying] = useState(false);
  const [rate, setRate] = useState<1 | 1.5 | 2>(1);
  const audioRef = useRef<HTMLAudioElement | null>(null);

  const defaultMime =
    content.kind === "photo" || content.kind === "sticker"
      ? "image/png"
      : content.kind === "video" || content.kind === "animation"
        ? "video/mp4"
        : content.kind === "voice_note" || content.kind === "audio"
          ? "audio/ogg"
          : content.mime_type || "application/octet-stream";

  useEffect(() => {
    let active = true;
    let objectUrl: string | null = null;

    async function hydrate() {
      if (!mediaFile) {
        setResolvedUrl(null);
        return;
      }
      try {
        if (mediaFile.vault_media_id) {
          const url = await readSecretMedia(
            chatId,
            mediaFile.vault_media_id,
            mediaFile.mime_type ?? defaultMime,
          );
          if (!active) {
            if (url.startsWith("blob:")) URL.revokeObjectURL(url);
            return;
          }
          if (url.startsWith("blob:")) objectUrl = url;
          setResolvedUrl(url);
        } else if (mediaFile.local_path) {
          const url = await resolveMediaUrl(mediaFile.local_path);
          if (active) setResolvedUrl(url);
        } else {
          setResolvedUrl(null);
        }
      } catch {
        if (active) setResolvedUrl(null);
      }
    }

    void hydrate();
    return () => {
      active = false;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [chatId, mediaFile, defaultMime, readSecretMedia, resolveMediaUrl]);

  const bars = useMemo(
    () => (content.kind === "voice_note" ? parseWaveformBars(content.waveform) : []),
    [content],
  );

  const requestDownload = () =>
    void onDispatch({
      command: "download_media",
      chat_id: chatId,
      file_id: content.file_id,
      mime_type: defaultMime,
    });

  const cancelDownload = () =>
    void onDispatch({ command: "cancel_media_download", file_id: content.file_id });

  const progressPct =
    mediaFile && mediaFile.size > 0
      ? Math.min(100, Math.round((mediaFile.downloaded_size / mediaFile.size) * 100))
      : 0;

  if (content.kind === "photo") {
    const captionText = content.caption.text;
    const veiled = content.has_spoiler && !spoilerRevealed;
    return (
      <div className="media-photo-wrap">
        {resolvedUrl ? (
          <div className="media-frame">
            <button
              type="button"
              className="media-img-trigger"
              aria-label={captionText ? `Open photo: ${captionText}` : "Open photo in Lightbox"}
              onClick={() => {
                if (veiled) {
                  setSpoilerRevealed(true);
                } else {
                  onOpenLightbox({
                    src: resolvedUrl,
                    caption: captionText || undefined,
                    isVaulted: isSecretChat || Boolean(mediaFile?.vault_media_id),
                  });
                }
              }}
            >
              <img
                src={resolvedUrl}
                alt={captionText || `Photo #${content.file_id}`}
                className={veiled ? "media-img spoiler-blurred" : "media-img"}
              />
              {veiled && <span className="media-spoiler-pill">Reveal Photo Spoiler</span>}
            </button>
            {isSecretChat && (
              <span className="media-vault-chip">
                <IconLock size={11} /> [VAULTED]
              </span>
            )}
          </div>
        ) : (
          <div className="media-download-card">
            <span className="pane-subtitle">Photo #{content.file_id}</span>
            {mediaFile?.is_downloading_active ? (
              <button type="button" className="btn" onClick={cancelDownload}>
                Cancel ({progressPct}%)
              </button>
            ) : (
              <button type="button" className="btn" onClick={requestDownload}>
                <IconDownload size={13} /> Load Photo
              </button>
            )}
          </div>
        )}
        {captionText && (
          <div className="media-caption">
            <FormattedTextView value={content.caption} />
          </div>
        )}
      </div>
    );
  }

  if (content.kind === "video" || content.kind === "animation") {
    const isAnim = content.kind === "animation";
    const veiled = content.kind === "video" && content.has_spoiler && !spoilerRevealed;
    return (
      <div className="media-photo-wrap">
        {resolvedUrl ? (
          <div className="media-frame">
            <video
              src={resolvedUrl}
              controls={!isAnim}
              autoPlay={isAnim}
              loop={isAnim}
              muted={isAnim}
              playsInline
              className={veiled ? "media-video spoiler-blurred" : "media-video"}
            />
            {veiled && (
              <button
                type="button"
                className="media-spoiler-pill"
                onClick={() => setSpoilerRevealed(true)}
              >
                Reveal Video Spoiler
              </button>
            )}
            <span className="media-duration-chip">{formatDuration(content.duration)}</span>
          </div>
        ) : (
          <div className="media-download-card">
            <span className="pane-subtitle">
              {isAnim ? "GIF" : "Video"} · {formatDuration(content.duration)}
            </span>
            <button type="button" className="btn" onClick={requestDownload}>
              <IconDownload size={13} /> Load {isAnim ? "GIF" : "Video"}
            </button>
          </div>
        )}
        {content.caption.text && (
          <div className="media-caption">
            <FormattedTextView value={content.caption} />
          </div>
        )}
      </div>
    );
  }

  if (content.kind === "voice_note" || content.kind === "audio") {
    const togglePlay = () => {
      const el = audioRef.current;
      if (!el) return;
      if (playing) {
        el.pause();
        setPlaying(false);
      } else {
        el.playbackRate = rate;
        void el.play().then(() => setPlaying(true)).catch(() => setPlaying(false));
      }
    };
    const cycleRate = () => {
      const next: 1 | 1.5 | 2 = rate === 1 ? 1.5 : rate === 1.5 ? 2 : 1;
      setRate(next);
      if (audioRef.current) audioRef.current.playbackRate = next;
    };
    return (
      <div className="voice-player">
        {resolvedUrl && (
          <audio
            ref={audioRef}
            src={resolvedUrl}
            onEnded={() => setPlaying(false)}
            preload="metadata"
          />
        )}
        <button
          type="button"
          className="voice-play-btn"
          aria-label={playing ? "Pause audio" : "Play audio"}
          onClick={resolvedUrl ? togglePlay : requestDownload}
        >
          {resolvedUrl ? playing ? <IconPause size={13} /> : <IconPlay size={13} /> : <IconDownload size={13} />}
        </button>
        <div className="voice-body">
          {content.kind === "voice_note" ? (
            <div className="voice-waveform" aria-hidden="true">
              {bars.map((h, i) => (
                <span key={i} className="voice-bar" style={{ height: `${h}%` }} />
              ))}
            </div>
          ) : (
            <strong className="voice-title">
              {content.performer ? `${content.performer} — ${content.title}` : content.title}
            </strong>
          )}
          <div className="voice-meta">
            <span>{formatDuration(content.duration)}</span>
            {isSecretChat && <span className="status-tag accent">[VAULTED]</span>}
          </div>
        </div>
        <button
          type="button"
          className="voice-rate-btn"
          aria-label="Playback speed"
          onClick={cycleRate}
        >
          {rate}x
        </button>
      </div>
    );
  }

  if (content.kind === "sticker") {
    return (
      <div className="sticker-wrap">
        {resolvedUrl ? (
          <img
            src={resolvedUrl}
            alt={`Sticker ${content.emoji}`}
            className="sticker-img"
            width={Math.min(content.width || 168, 180)}
            height={Math.min(content.height || 168, 180)}
          />
        ) : (
          <button type="button" className="btn" onClick={requestDownload}>
            Sticker {content.emoji}
          </button>
        )}
      </div>
    );
  }

  return (
    <div className="media-photo-wrap">
      <div className="doc-row">
        <div className="doc-icon-box">
          <IconFile size={18} />
        </div>
        <div className="doc-info">
          <div className="doc-title-line">
            <strong className="doc-name">{content.file_name || `File #${content.file_id}`}</strong>
            {isSecretChat && <span className="status-tag accent">[VAULTED]</span>}
          </div>
          <span className="pane-subtitle">
            {formatDocumentType(content.mime_type, content.file_name)}
            {mediaFile?.size ? ` · ${formatBytes(mediaFile.size)}` : ""}
          </span>
        </div>
        {!mediaFile?.is_downloading_completed && (
          <button
            type="button"
            className="btn"
            onClick={mediaFile?.is_downloading_active ? cancelDownload : requestDownload}
          >
            {mediaFile?.is_downloading_active ? `${progressPct}%` : <IconDownload size={14} />}
          </button>
        )}
      </div>
      {content.caption.text && (
        <div className="media-caption">
          <FormattedTextView value={content.caption} />
        </div>
      )}
    </div>
  );
}
