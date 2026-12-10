import { useRef } from "react";
import { RichMarkdown } from "./RichMarkdown";

interface MarkdownEditorProps {
  value: string;
  onChange: (value: string) => void;
  ariaLabel: string;
  placeholder?: string;
  rows?: number;
}

interface MarkdownTool {
  label: string;
  title: string;
  before: string;
  after?: string;
  placeholder?: string;
  linePrefix?: boolean;
}

const TOOLS: MarkdownTool[] = [
  { label: "B", title: "Bold", before: "**", after: "**", placeholder: "bold" },
  { label: "I", title: "Italic", before: "*", after: "*", placeholder: "italic" },
  { label: "H2", title: "Heading", before: "## ", linePrefix: true, placeholder: "Heading" },
  { label: "•", title: "Bullet list", before: "- ", linePrefix: true, placeholder: "Item" },
  { label: "1.", title: "Numbered list", before: "1. ", linePrefix: true, placeholder: "Item" },
  { label: "</>", title: "Inline code", before: "`", after: "`", placeholder: "code" },
  { label: ">", title: "Quote", before: "> ", linePrefix: true, placeholder: "Quote" },
  { label: "Link", title: "Link", before: "[", after: "](https://)", placeholder: "label" },
];

export function MarkdownEditor({
  value,
  onChange,
  ariaLabel,
  placeholder,
  rows = 14,
}: MarkdownEditorProps) {
  const ref = useRef<HTMLTextAreaElement>(null);

  const apply = (tool: MarkdownTool) => {
    const el = ref.current;
    if (!el) return;
    const start = el.selectionStart;
    const end = el.selectionEnd;
    const selected = value.slice(start, end) || tool.placeholder || "";
    const prefix = tool.linePrefix && start > 0 && value[start - 1] !== "\n" ? `\n${tool.before}` : tool.before;
    const inserted = `${prefix}${selected}${tool.after ?? ""}`;
    const next = `${value.slice(0, start)}${inserted}${value.slice(end)}`;
    onChange(next);
    requestAnimationFrame(() => {
      el.focus();
      const cursor = start + prefix.length + selected.length + (tool.after?.length ?? 0);
      el.setSelectionRange(cursor, cursor);
    });
  };

  return (
    <div className="md-editor">
      <div className="md-toolbar" role="toolbar" aria-label="Markdown formatting">
        {TOOLS.map((tool) => (
          <button
            key={tool.label}
            type="button"
            className="md-tool"
            title={tool.title}
            aria-label={tool.title}
            onClick={() => apply(tool)}
          >
            {tool.label}
          </button>
        ))}
      </div>
      <textarea
        ref={ref}
        className="md-textarea"
        aria-label={ariaLabel}
        placeholder={placeholder}
        rows={rows}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        spellCheck={false}
      />
      <div className="md-preview" aria-label="Markdown preview">
        {value.trim() ? (
          <RichMarkdown text={value} />
        ) : (
          <span className="md-preview-empty">Preview appears here.</span>
        )}
      </div>
    </div>
  );
}
