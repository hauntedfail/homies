import { useState, type ReactNode } from "react";
import type { FormattedText, TextEntity } from "../types/core";

interface FormattedTextViewProps {
  value: FormattedText;
}

interface TextSegment {
  key: string;
  text: string;
  entity?: TextEntity;
}

function splitSegments(formatted: FormattedText): TextSegment[] {
  const { text, entities } = formatted;
  if (!entities || entities.length === 0) {
    return [{ key: "plain-0", text }];
  }

  const sorted = [...entities]
    .filter((e) => e.length > 0 && e.offset >= 0 && e.offset < text.length)
    .sort((a, b) => a.offset - b.offset || b.length - a.length);

  const segments: TextSegment[] = [];
  let cursor = 0;
  let seq = 0;

  for (const entity of sorted) {
    const start = Math.max(entity.offset, cursor);
    const end = Math.min(entity.offset + entity.length, text.length);
    if (start >= end) continue;
    if (start > cursor) {
      segments.push({ key: `t-${seq++}`, text: text.slice(cursor, start) });
    }
    segments.push({ key: `e-${seq++}`, text: text.slice(start, end), entity });
    cursor = end;
  }

  if (cursor < text.length) {
    segments.push({ key: `t-${seq++}`, text: text.slice(cursor) });
  }
  return trimNewlineAfterBlocks(segments);
}

const BLOCK_ENTITY_KINDS = new Set<string>([
  "pre",
  "pre_code",
  "block_quote",
  "expandable_block_quote",
]);

/** A block entity already ends its line, so the newline that follows it would render as an empty row. */
function trimNewlineAfterBlocks(segments: TextSegment[]): TextSegment[] {
  return segments.flatMap((seg, i) => {
    const prev = segments[i - 1];
    const followsBlock = prev?.entity ? BLOCK_ENTITY_KINDS.has(prev.entity.entity_type.kind) : false;
    if (!followsBlock || !seg.text.startsWith("\n")) return [seg];
    const text = seg.text.slice(1);
    return text ? [{ ...seg, text }] : [];
  });
}

const SAFE_LINK_PROTOCOLS = new Set(["http:", "https:", "tg:"]);

function isSafeLinkUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw);
    return SAFE_LINK_PROTOCOLS.has(parsed.protocol);
  } catch {
    return false;
  }
}

export function FormattedTextView({ value }: FormattedTextViewProps) {
  const [revealedSpoilers, setRevealedSpoilers] = useState<Record<string, boolean>>({});
  const segments = splitSegments(value);

  const renderSegment = (seg: TextSegment): ReactNode => {
    const ent = seg.entity;
    if (!ent) return <span key={seg.key}>{seg.text}</span>;

    switch (ent.entity_type.kind) {
      case "bold":
        return <strong key={seg.key}>{seg.text}</strong>;
      case "italic":
        return <em key={seg.key}>{seg.text}</em>;
      case "underline":
        return <u key={seg.key}>{seg.text}</u>;
      case "strikethrough":
        return <s key={seg.key}>{seg.text}</s>;
      case "spoiler": {
        const revealed = Boolean(revealedSpoilers[seg.key]);
        return (
          <button
            key={seg.key}
            type="button"
            className={revealed ? "spoiler-chip revealed" : "spoiler-chip"}
            aria-pressed={revealed}
            onClick={() =>
              setRevealedSpoilers((prev) => ({ ...prev, [seg.key]: !prev[seg.key] }))
            }
          >
            {seg.text}
          </button>
        );
      }
      case "code":
        return (
          <code key={seg.key} className="inline-code">
            {seg.text}
          </code>
        );
      case "pre":
      case "pre_code":
        return (
          <pre key={seg.key} className="pre-code-block">
            {ent.entity_type.language && (
              <span className="pre-code-lang">{ent.entity_type.language}</span>
            )}
            <code>{seg.text}</code>
          </pre>
        );
      case "block_quote":
      case "expandable_block_quote":
        return (
          <blockquote key={seg.key} className="quote-block">
            {seg.text}
          </blockquote>
        );
      case "text_url": {
        if (!isSafeLinkUrl(ent.entity_type.url)) {
          return <span key={seg.key}>{seg.text}</span>;
        }
        return (
          <a
            key={seg.key}
            className="text-link"
            href={ent.entity_type.url}
            title={ent.entity_type.url}
            target="_blank"
            rel="noopener noreferrer"
          >
            {seg.text}
          </a>
        );
      }
      case "mention":
      case "hashtag":
      case "bot_command":
        return (
          <span key={seg.key} style={{ color: "var(--accent-soft)", fontWeight: 600 }}>
            {seg.text}
          </span>
        );
      default:
        return <span key={seg.key}>{seg.text}</span>;
    }
  };

  return <div style={{ whiteSpace: "pre-wrap", lineHeight: 1.48 }}>{segments.map(renderSegment)}</div>;
}
