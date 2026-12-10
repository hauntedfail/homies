import { Fragment, useState, type ReactNode } from "react";
import { openImageViewer } from "./ImageViewer";

interface RichMarkdownProps {
  text: string;
}

type BlockNode =
  | { kind: "code"; lang: string; code: string }
  | { kind: "heading"; level: number; text: string }
  | { kind: "hr" }
  | { kind: "quote"; lines: string[] }
  | { kind: "ul"; items: string[] }
  | { kind: "ol"; items: string[] }
  | { kind: "table"; headers: string[]; rows: string[][] }
  | { kind: "paragraph"; lines: string[] };

const INLINE_TOKEN_RE =
  /(!\[[^\]\n]*\]\([^)\s]+\)|`[^`\n]+`|\*\*[^*\n]+\*\*|~~[^~\n]+~~|\*[^*\n]+\*|\[[^\]\n]+\]\((?:https?:\/\/|mailto:)[^)\s]+\)|https?:\/\/[^\s<>()]+|@[A-Za-z0-9._-]+)/g;

function renderInline(text: string, keyPrefix: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  let cursor = 0;
  let matchIndex = 0;
  INLINE_TOKEN_RE.lastIndex = 0;

  for (let m = INLINE_TOKEN_RE.exec(text); m !== null; m = INLINE_TOKEN_RE.exec(text)) {
    if (m.index > cursor) {
      nodes.push(text.slice(cursor, m.index));
    }
    const token = m[0];
    const k = `${keyPrefix}-${matchIndex++}`;
    const imageMatch = token.match(/^!\[([^\]]*)\]\(([^)]+)\)$/);
    if (imageMatch) {
      const alt = imageMatch[1];
      const src = imageMatch[2];
      nodes.push(
        <button
          key={k}
          type="button"
          className="md-image-button"
          title={alt || "Open image"}
          onClick={() => openImageViewer({ src, alt })}
        >
          <img className="md-image" src={src} alt={alt} loading="lazy" />
        </button>,
      );
    } else if (token.startsWith("`") && token.endsWith("`")) {
      nodes.push(
        <code key={k} className="md-inline-code">
          {token.slice(1, -1)}
        </code>,
      );
    } else if (token.startsWith("**") && token.endsWith("**")) {
      nodes.push(<strong key={k}>{token.slice(2, -2)}</strong>);
    } else if (token.startsWith("~~") && token.endsWith("~~")) {
      nodes.push(<del key={k}>{token.slice(2, -2)}</del>);
    } else if (token.startsWith("*") && token.endsWith("*")) {
      nodes.push(<em key={k}>{token.slice(1, -1)}</em>);
    } else if (token.startsWith("[")) {
      const splitIdx = token.indexOf("](");
      const label = token.slice(1, splitIdx);
      const href = token.slice(splitIdx + 2, -1);
      nodes.push(
        <a key={k} className="md-link" href={href} target="_blank" rel="noopener noreferrer">
          {label}
        </a>,
      );
    } else if (token.startsWith("http://") || token.startsWith("https://")) {
      nodes.push(
        <a key={k} className="md-link" href={token} target="_blank" rel="noopener noreferrer">
          {token}
        </a>,
      );
    } else if (token.startsWith("@")) {
      nodes.push(
        <span key={k} className="md-mention">
          {token}
        </span>,
      );
    } else {
      nodes.push(token);
    }
    cursor = m.index + token.length;
  }

  if (cursor < text.length) {
    nodes.push(text.slice(cursor));
  }
  return nodes;
}

function splitTableRow(line: string): string[] {
  const trimmed = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  return trimmed.split("|").map((cell) => cell.trim());
}

function isTableSeparator(line: string): boolean {
  const cells = splitTableRow(line);
  return cells.length > 0 && cells.every((c) => /^:?-{3,}:?$/.test(c));
}

function parseBlocks(raw: string): BlockNode[] {
  const lines = raw.replace(/\r\n/g, "\n").split("\n");
  const blocks: BlockNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i++;
      continue;
    }

    const fence = trimmed.match(/^```([\w-]*)\s*$/);
    if (fence) {
      const lang = fence[1] || "code";
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++;
      blocks.push({ kind: "code", lang, code: codeLines.join("\n") });
      continue;
    }

    if (/^(?:---|\*\*\*|___)$/.test(trimmed)) {
      blocks.push({ kind: "hr" });
      i++;
      continue;
    }

    const heading = trimmed.match(/^(#{1,4})\s+(.+)$/);
    if (heading) {
      blocks.push({ kind: "heading", level: heading[1].length, text: heading[2] });
      i++;
      continue;
    }

    if (
      trimmed.includes("|") &&
      i + 1 < lines.length &&
      isTableSeparator(lines[i + 1])
    ) {
      const headers = splitTableRow(trimmed);
      i += 2;
      const rows: string[][] = [];
      while (i < lines.length && lines[i].trim().includes("|")) {
        rows.push(splitTableRow(lines[i]));
        i++;
      }
      blocks.push({ kind: "table", headers, rows });
      continue;
    }

    if (trimmed.startsWith(">")) {
      const qLines: string[] = [];
      while (i < lines.length && lines[i].trim().startsWith(">")) {
        qLines.push(lines[i].trim().replace(/^>\s?/, ""));
        i++;
      }
      blocks.push({ kind: "quote", lines: qLines });
      continue;
    }

    if (/^[-*+]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*+]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*+]\s+/, ""));
        i++;
      }
      blocks.push({ kind: "ul", items });
      continue;
    }

    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ""));
        i++;
      }
      blocks.push({ kind: "ol", items });
      continue;
    }

    const pLines: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() !== "" &&
      !lines[i].trim().startsWith("```") &&
      !/^#{1,4}\s+/.test(lines[i].trim()) &&
      !/^[-*+]\s+/.test(lines[i].trim()) &&
      !/^\d+\.\s+/.test(lines[i].trim()) &&
      !lines[i].trim().startsWith(">") &&
      !/^(?:---|\*\*\*|___)$/.test(lines[i].trim())
    ) {
      pLines.push(lines[i]);
      i++;
    }
    if (pLines.length > 0) {
      blocks.push({ kind: "paragraph", lines: pLines });
    }
  }

  return blocks;
}

function CodeBlock({ lang, code }: { lang: string; code: string }) {
  const [copied, setCopied] = useState(false);

  return (
    <div className="md-code-block">
      <div className="md-code-header">
        <span>{lang}</span>
        <button
          type="button"
          className="md-code-copy"
          onClick={() => {
            void navigator.clipboard?.writeText(code);
            setCopied(true);
            window.setTimeout(() => setCopied(false), 1200);
          }}
        >
          {copied ? "Copied" : "Copy"}
        </button>
      </div>
      <pre className="md-code-pre">
        <code>{code}</code>
      </pre>
    </div>
  );
}

export function RichMarkdown({ text }: RichMarkdownProps) {
  const blocks = parseBlocks(text);

  if (blocks.length === 0) {
    return <div className="msg-body-text">{text}</div>;
  }

  return (
    <div className="msg-markdown">
      {blocks.map((block, idx) => {
        switch (block.kind) {
          case "code":
            return <CodeBlock key={idx} lang={block.lang} code={block.code} />;
          case "hr":
            return <hr key={idx} />;
          case "heading": {
            const content = renderInline(block.text, `h-${idx}`);
            if (block.level === 1) return <h1 key={idx}>{content}</h1>;
            if (block.level === 2) return <h2 key={idx}>{content}</h2>;
            if (block.level === 3) return <h3 key={idx}>{content}</h3>;
            return <h4 key={idx}>{content}</h4>;
          }
          case "quote":
            return (
              <blockquote key={idx}>
                {block.lines.map((line, lIdx) => (
                  <Fragment key={lIdx}>
                    {renderInline(line, `q-${idx}-${lIdx}`)}
                    {lIdx < block.lines.length - 1 && <br />}
                  </Fragment>
                ))}
              </blockquote>
            );
          case "ul":
            return (
              <ul key={idx}>
                {block.items.map((item, iIdx) => (
                  <li key={iIdx}>{renderInline(item, `ul-${idx}-${iIdx}`)}</li>
                ))}
              </ul>
            );
          case "ol":
            return (
              <ol key={idx}>
                {block.items.map((item, iIdx) => (
                  <li key={iIdx}>{renderInline(item, `ol-${idx}-${iIdx}`)}</li>
                ))}
              </ol>
            );
          case "table":
            return (
              <div key={idx} className="md-table-wrap">
                <table>
                  <thead>
                    <tr>
                      {block.headers.map((h, hIdx) => (
                        <th key={hIdx}>{renderInline(h, `th-${idx}-${hIdx}`)}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {block.rows.map((row, rIdx) => (
                      <tr key={rIdx}>
                        {block.headers.map((_, cIdx) => (
                          <td key={cIdx}>{renderInline(row[cIdx] ?? "", `td-${idx}-${rIdx}-${cIdx}`)}</td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            );
          case "paragraph":
            return (
              <p key={idx}>
                {block.lines.map((line, lIdx) => (
                  <Fragment key={lIdx}>
                    {renderInline(line, `p-${idx}-${lIdx}`)}
                    {lIdx < block.lines.length - 1 && <br />}
                  </Fragment>
                ))}
              </p>
            );
        }
      })}
    </div>
  );
}
