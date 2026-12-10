const EFFORT_OPTIONS: Array<{ value: string; label: string }> = [
  { value: "", label: "Auto" },
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "xhigh", label: "Max" },
];

interface ModelEffortBarProps {
  model: string;
  effort: string;
  availableModels: string[];
  disabled?: boolean;
  onChangeModel: (model: string) => void;
  onChangeEffort: (effort: string) => void;
}

export function ModelEffortBar({
  model,
  effort,
  availableModels,
  disabled = false,
  onChangeModel,
  onChangeEffort,
}: ModelEffortBarProps) {
  return (
    <div className="model-effort-bar">
      <div className="model-effort-controls">
        <select
          className="composer-model-select"
          aria-label="Model selection"
          disabled={disabled}
          value={model}
          onChange={(e) => onChangeModel(e.target.value)}
        >
          <option value="">Model: Default</option>
          {availableModels.map((opt) => (
            <option key={opt} value={opt}>
              {opt}
            </option>
          ))}
        </select>

        <div className="effort-segmented" role="group" aria-label="Reasoning effort">
          {EFFORT_OPTIONS.map((opt) => (
            <button
              key={opt.label}
              type="button"
              disabled={disabled}
              className={effort === opt.value ? "effort-seg-btn active" : "effort-seg-btn"}
              aria-pressed={effort === opt.value}
              onClick={() => onChangeEffort(opt.value)}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
