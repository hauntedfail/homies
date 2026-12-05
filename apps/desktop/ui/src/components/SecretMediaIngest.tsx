import { useState, type FormEvent } from "react";
import type { Dispatch } from "../state/planes";

interface SecretMediaIngestProps {
  chatId: number;
  onDispatch: Dispatch;
}

/**
 * Seals a plaintext Secret Chat media file into the encrypted vault. The engine shreds
 * the plaintext source after sealing, so the path is always entered explicitly.
 */
export function SecretMediaIngest({ chatId, onDispatch }: SecretMediaIngestProps) {
  const [open, setOpen] = useState(false);
  const [path, setPath] = useState("");
  const [mimeType, setMimeType] = useState("application/octet-stream");

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const plaintextPath = path.trim();
    if (!plaintextPath) return;
    await onDispatch({
      command: "ingest_secret_media",
      chat_id: chatId,
      media_id: `vault-${chatId}-${Date.now()}`,
      mime_type: mimeType.trim() || "application/octet-stream",
      plaintext_path: plaintextPath,
    });
    setPath("");
    setOpen(false);
  };

  if (!open) {
    return (
      <button type="button" className="btn" onClick={() => setOpen(true)}>
        Seal Vault Media
      </button>
    );
  }

  return (
    <form className="row-wrap" onSubmit={handleSubmit} aria-label="Seal secret media into vault">
      <input
        aria-label="Plaintext media file path"
        className="input"
        style={{ width: 220, padding: "3px 6px" }}
        placeholder="Path of the downloaded plaintext file"
        value={path}
        onChange={(e) => setPath(e.target.value)}
      />
      <input
        aria-label="Media MIME type"
        className="input"
        style={{ width: 170, padding: "3px 6px" }}
        value={mimeType}
        onChange={(e) => setMimeType(e.target.value)}
      />
      <button type="submit" className="btn btn-accent" disabled={!path.trim()}>
        Seal &amp; Shred Source
      </button>
      <button type="button" className="btn btn-ghost" onClick={() => setOpen(false)}>
        Cancel
      </button>
    </form>
  );
}
