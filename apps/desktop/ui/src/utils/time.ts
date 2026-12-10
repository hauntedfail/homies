export function formatMessageTime(unixSecs?: number | null): string {
  if (!unixSecs) return "";
  const date = new Date(unixSecs * 1000);
  const hh = String(date.getHours()).padStart(2, "0");
  const mm = String(date.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}
