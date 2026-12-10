import { useRef, type RefObject } from "react";
import { RichMarkdown } from "./RichMarkdown";

interface MarkdownEditorProps {
  value: string;
  onChange: (value: string) => void;
  ariaLabel: string;
  placeholder?: string;
  rows?: number;
  toolbar?: "full" | "compact";
  showPreview?: boolean;
  readOnly?: boolean;
  className?: string;
  textareaRef?: RefObject<HTMLTextAreaElement | null>;
}

interface MarkdownTool {
  label: string;
  title: string;
  before: string;
  after?: string;
  placeholder?: string;
  linePrefix?: boolean;
}

const bold: MarkdownTool = { label: "B", title: "Bold", before: "**", after: "**", placeholder: "bold" };
const italic: MarkdownTool = { label: "I", title: "Italic", before: "*", after: "*", placeholder: "italic" };
const heading: MarkdownTool = { label: "H2", title: "Heading", before: "## ", linePrefix: true, placeholder: "Heading" };
const COMPACT_TOOLS = [{ ...heading, title: "Heading 2" }, bold, italic];
const FULL_TOOLS: MarkdownTool[] = [
  bold, italic, heading,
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
  toolbar = "full",
  showPreview = true,
  readOnly = false,
  className = "",
  textareaRef,
}: MarkdownEditorProps) {
  const internalRef = useRef<HTMLTextAreaElement>(null);
  const ref = textareaRef ?? internalRef;
  const tools = toolbar === "compact" ? COMPACT_TOOLS : FULL_TOOLS;

  const apply = (tool: MarkdownTool) => {
    const el = ref.current;
    if (!el || readOnly) return;
    const start = el.selectionStart;
    const end = el.selectionEnd;
    const selected = value.slice(start, end) || tool.placeholder || "";
    const prefix =
      tool.linePrefix && start > 0 && value[start - 1] !== "\n" ? `\n${tool.before}` : tool.before;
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
    <div className={className ? `md-editor ${className}` : "md-editor"}>
      {!readOnly && (
        <div className="md-toolbar" role="toolbar" aria-label="Markdown formatting">
          {tools.map((tool) => (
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
      )}
      <textarea
        ref={ref}
        className="md-textarea"
        aria-label={ariaLabel}
        placeholder={placeholder}
        rows={rows}
        value={value}
        readOnly={readOnly}
        onChange={(event) => {
          if (!readOnly) onChange(event.target.value);
        }}
        spellCheck={false}
      />
      {showPreview && (
        <div className="md-preview" aria-label="Markdown preview">
          {value.trim() ? (
            <RichMarkdown text={value} />
          ) : (
            <span className="md-preview-empty">Preview appears here.</span>
          )}
        </div>
      )}
    </div>
  );
}
