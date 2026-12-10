export const THINKING_PHRASES = [
  "Pondering...",
  "Cogitating...",
  "Noodling...",
  "Percolating...",
  "Reticulating splines...",
  "Synthesizing...",
  "Tinkering...",
  "Weaving...",
  "Whirring...",
  "Mulling over the edges...",
  "Warming the cache...",
  "Topologically sorting...",
  "Bisecting the problem...",
  "Memoizing the obvious...",
  "Garbage collecting assumptions...",
  "Type-checking reality...",
  "Searching the proof tree...",
  "Register allocating...",
  "Tail-call optimizing...",
  "Unfurling the stack...",
  "Hash-partitioning thoughts...",
  "Reaching consensus...",
  "Reducing entropy...",
  "Serializing the idea...",
  "Idempotency-checking...",
  "Scheduling the scheduler...",
  "Coloring the graph...",
  "Pruning dead branches...",
  "Saturating the arithmetic...",
  "Interpolating the gaps...",
  "Locking the critical section...",
  "Defragmenting the plan...",
] as const;

const GENERIC_STATUS = /^(thinking|running|working|processing|agent|busy)\b/i;

export function resolveThinkingPhrase(label: string | undefined, tick: number): string {
  if (label && !GENERIC_STATUS.test(label.trim())) return label;
  return THINKING_PHRASES[tick % THINKING_PHRASES.length];
}
