import { useEffect, useMemo, useRef, useState } from "react";
import type { GatewayView, UnifiedConversationSummary } from "../types/core";
import { resolveConversationAvatar } from "../utils/avatars";
import { Avatar } from "./Avatar";
import { IconCheck, IconChevronDown, IconSearch, IconSparkModel } from "./Icons";

interface ComposerControlsProps {
  conversation: UnifiedConversationSummary | null;
  gateway: GatewayView | null;
  model: string;
  provider: string;
  effort: string;
  disabled?: boolean;
  onSelectModel: (model: string, provider: string) => void;
  onSelectEffort: (effort: string) => void;
}

interface EffortLevel {
  value: string;
  shortLabel: string;
  bars: number;
  hint: string;
}

const EFFORT_LEVELS: EffortLevel[] = [
  { value: "none", shortLabel: "Off", bars: 0, hint: "Direct response without extended thinking" },
  { value: "low", shortLabel: "Low", bars: 1, hint: "Quick light reasoning for straightforward prompts" },
  { value: "medium", shortLabel: "Med", bars: 2, hint: "Balanced depth and latency for everyday tasks" },
  { value: "high", shortLabel: "High", bars: 3, hint: "Thorough multi-step verification and critique" },
  { value: "xhigh", shortLabel: "Max", bars: 4, hint: "Maximum reasoning budget for hard problems" },
];

interface CatalogEntry {
  model: string;
  providerSlug: string;
  providerName: string;
  reasoning: boolean;
  fast: boolean;
}

function EffortGlyph({ level, muted = false }: { level: string; muted?: boolean }) {
  const activeCount =
    level === "none" ? 0 : level === "low" ? 1 : level === "high" ? 3 : level === "xhigh" || level === "max" ? 4 : 2;
  const heights = [4, 6.5, 9, 11.5];
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" className="effort-glyph" aria-hidden="true">
      {heights.map((h, i) => {
        const lit = i < activeCount;
        return (
          <rect
            key={i}
            x={1.5 + i * 3.1}
            y={12.5 - h}
            width="2"
            height={h}
            rx="0.9"
            fill="currentColor"
            opacity={muted ? (lit ? 0.55 : 0.2) : lit ? 0.95 : 0.22}
          />
        );
      })}
    </svg>
  );
}

function shortModelName(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return "Default";
  const slashIdx = trimmed.lastIndexOf("/");
  if (slashIdx >= 0 && slashIdx < trimmed.length - 1) {
    return trimmed.slice(slashIdx + 1);
  }
  return trimmed;
}

export function ComposerControls({
  conversation,
  gateway,
  model,
  provider,
  effort,
  disabled = false,
  onSelectModel,
  onSelectEffort,
}: ComposerControlsProps) {
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState("");
  const sheetRef = useRef<HTMLDivElement>(null);

  const catalog = useMemo<CatalogEntry[]>(() => {
    if (!conversation || conversation.kind !== "direct") return [];
    const seen = new Set<string>();
    const rows: CatalogEntry[] = [];

    for (const gp of gateway?.model_providers ?? []) {
      for (const id of gp.models) {
        const key = `${gp.slug}::${id}`;
        if (seen.has(key)) continue;
        seen.add(key);
        const cap = gp.capabilities?.[id];
        rows.push({
          model: id,
          providerSlug: gp.slug,
          providerName: gp.name || gp.slug,
          reasoning: Boolean(cap?.reasoning),
          fast: Boolean(cap?.fast),
        });
      }
    }

    for (const prof of gateway?.profiles ?? []) {
      if (!prof.model) continue;
      if (rows.some((r) => r.model === prof.model)) continue;
      const slug = gateway?.current_provider || prof.name || "gateway";
      rows.push({
        model: prof.model,
        providerSlug: slug,
        providerName: prof.display_name || prof.name,
        reasoning: true,
        fast: false,
      });
    }

    const active = model || conversation.model || gateway?.current_model || "";
    if (active && !rows.some((r) => r.model === active)) {
      const slug = provider || conversation.provider || gateway?.current_provider || "gateway";
      rows.push({
        model: active,
        providerSlug: slug,
        providerName: slug,
        reasoning: true,
        fast: false,
      });
    }
    return rows;
  }, [conversation, gateway, model, provider]);

  useEffect(() => {
    setOpen(false);
    setFilter("");
  }, [conversation?.id]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      if (sheetRef.current && !sheetRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  // Multi-gateway rooms run per-member gateway profiles rather than a single global override.
  if (!conversation || conversation.kind !== "direct") {
    return null;
  }

  const effectiveModel = model || conversation.model || gateway?.current_model || "";
  const activeEntry =
    catalog.find((c) => c.model === effectiveModel && (!provider || c.providerSlug === provider)) ??
    catalog.find((c) => c.model === effectiveModel) ??
    null;
  const effectiveProvider =
    provider || conversation.provider || activeEntry?.providerSlug || gateway?.current_provider || "";
  const supportsReasoning = activeEntry ? activeEntry.reasoning : catalog.length === 0;
  const effectiveEffort = effort || conversation.reasoning_effort || "medium";
  const currentEffortMeta =
    EFFORT_LEVELS.find((l) => l.value === effectiveEffort) ?? EFFORT_LEVELS[2];

  const q = filter.trim().toLowerCase();
  const visibleCatalog = q
    ? catalog.filter(
        (c) =>
          c.model.toLowerCase().includes(q) ||
          c.providerName.toLowerCase().includes(q) ||
          c.providerSlug.toLowerCase().includes(q),
      )
    : catalog;

  const groupedProviders = Array.from(
    visibleCatalog.reduce((map, entry) => {
      const list = map.get(entry.providerSlug) ?? {
        name: entry.providerName,
        items: [] as CatalogEntry[],
      };
      list.items.push(entry);
      map.set(entry.providerSlug, list);
      return map;
    }, new Map<string, { name: string; items: CatalogEntry[] }>()),
  );

  const activeAvatar = resolveConversationAvatar(conversation, gateway ? [gateway] : []);

  return (
    <div ref={sheetRef} className="composer-controls-wrap">
      <button
        type="button"
        className={open ? "composer-trigger active" : "composer-trigger"}
        aria-label="Model and reasoning settings"
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={disabled}
        onClick={() => setOpen((v) => !v)}
      >
        {activeAvatar.src ? (
          <Avatar
            src={activeAvatar.src}
            name={activeAvatar.name}
            seed={activeAvatar.seed}
            size="xs"
          />
        ) : (
          <IconSparkModel size={12} />
        )}
        <span className="composer-trigger-model">{shortModelName(effectiveModel)}</span>
        {supportsReasoning && (
          <>
            <span className="composer-trigger-sep" aria-hidden="true">
              ·
            </span>
            <EffortGlyph level={effectiveEffort} muted={!effort && !conversation.reasoning_effort} />
            <span className="composer-trigger-effort">{currentEffortMeta.shortLabel}</span>
          </>
        )}
        <IconChevronDown size={10} />
      </button>

      {open && (
        <div
          className="composer-sheet"
          role="dialog"
          aria-label="Gateway model and reasoning selector"
          data-glass-island="composer-model-sheet"
          data-glass-layer="3"
          data-glass-variant="overlay"
        >
          <div className="composer-sheet-head">
            <div className="row" style={{ gap: 7, minWidth: 0 }}>
              <Avatar
                src={activeAvatar.src}
                name={activeAvatar.name}
                seed={activeAvatar.seed}
                size="xs"
              />
              <span className="composer-sheet-title">
                {gateway?.display_name ?? conversation.gateway_id}
              </span>
            </div>
            <span className="composer-sheet-meta">
              {effectiveProvider || "gateway default"}
            </span>
          </div>

          {catalog.length > 6 && (
            <div className="composer-sheet-search">
              <IconSearch size={12} />
              <input
                aria-label="Filter models"
                className="composer-sheet-input"
                placeholder="Filter gateway models..."
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
              />
            </div>
          )}

          <div className="composer-sheet-list" role="listbox" aria-label="Gateway models">
            {groupedProviders.length === 0 ? (
              <div className="composer-sheet-empty">
                {catalog.length === 0
                  ? "Using gateway profile default"
                  : "No matching models on this gateway"}
              </div>
            ) : (
              groupedProviders.map(([slug, group]) => (
                <div key={slug} className="composer-sheet-group">
                  <div className="composer-sheet-group-label">{group.name}</div>
                  {group.items.map((item) => {
                    const selected =
                      item.model === effectiveModel &&
                      (!effectiveProvider || item.providerSlug === effectiveProvider);
                    return (
                      <button
                        key={`${item.providerSlug}:${item.model}`}
                        type="button"
                        role="option"
                        aria-selected={selected}
                        className={
                          selected
                            ? "composer-popover-item selected"
                            : "composer-popover-item"
                        }
                        onClick={() => {
                          onSelectModel(item.model, item.providerSlug);
                          if (!item.reasoning) {
                            setOpen(false);
                          }
                        }}
                      >
                        <span className="composer-option-main">
                          <span className="composer-option-name">{item.model}</span>
                          <span className="composer-option-sub">
                            {item.reasoning ? "Reasoning" : "Fast"}
                            {item.fast && item.reasoning ? " · Fast" : ""}
                          </span>
                        </span>
                        {selected && <IconCheck size={13} />}
                      </button>
                    );
                  })}
                </div>
              ))
            )}
          </div>

          {supportsReasoning && (
            <div className="composer-sheet-reasoning">
              <div className="composer-sheet-head compact">
                <span className="composer-sheet-group-label">Reasoning effort</span>
                <span className="composer-sheet-meta">{currentEffortMeta.shortLabel}</span>
              </div>
              <div className="effort-scale" role="group" aria-label="Reasoning effort">
                {EFFORT_LEVELS.map((lvl) => {
                  const active = effectiveEffort === lvl.value;
                  return (
                    <button
                      key={lvl.value}
                      type="button"
                      className={active ? "effort-step active" : "effort-step"}
                      aria-pressed={active}
                      onClick={() => onSelectEffort(lvl.value)}
                    >
                      <EffortGlyph level={lvl.value} muted={!active} />
                      <span>{lvl.shortLabel}</span>
                    </button>
                  );
                })}
              </div>
              <div className="composer-sheet-hint">{currentEffortMeta.hint}</div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
