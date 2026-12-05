import { useState } from "react";
import type { Dispatch } from "../state/planes";

interface SecretChatControlsProps {
  chatId: number;
  secretChatId: number;
  ttlSeconds: number;
  closed: boolean;
  onInspectFingerprint: (secretChatId: number) => void;
  onDispatch: Dispatch;
}

export const TTL_OPTIONS = [
  { label: "Off", value: 0 },
  { label: "30s", value: 30 },
  { label: "5m", value: 300 },
  { label: "1h", value: 3600 },
  { label: "24h", value: 86400 },
  { label: "7d", value: 604800 },
];

export function SecretChatControls({
  chatId,
  secretChatId,
  ttlSeconds,
  closed,
  onInspectFingerprint,
  onDispatch,
}: SecretChatControlsProps) {
  const [shredArmed, setShredArmed] = useState(false);
  const knownTtl = TTL_OPTIONS.some((opt) => opt.value === ttlSeconds);

  return (
    <>
      <label className="row" style={{ gap: 5 }}>
        <span className="pane-subtitle">TTL</span>
        <select
          aria-label="Self-destruct TTL"
          className="select"
          style={{ width: "auto", padding: "4px 8px", fontSize: 12 }}
          disabled={closed}
          value={ttlSeconds}
          onChange={(e) =>
            void onDispatch({
              command: "set_chat_auto_delete_time",
              chat_id: chatId,
              ttl: Number(e.target.value),
            })
          }
        >
          {!knownTtl && <option value={ttlSeconds}>{ttlSeconds}s</option>}
          {TTL_OPTIONS.map((opt) => (
            <option key={opt.value} value={opt.value}>
              {opt.label}
            </option>
          ))}
        </select>
      </label>
      <button
        type="button"
        className="btn"
        onClick={() => {
          onInspectFingerprint(secretChatId);
          void onDispatch({
            command: "inspect_secret_chat_fingerprint",
            secret_chat_id: secretChatId,
          });
        }}
      >
        Verify Key
      </button>
      {!closed &&
        (shredArmed ? (
          <>
            <button
              type="button"
              className="btn btn-danger"
              onClick={() => {
                setShredArmed(false);
                void onDispatch({
                  command: "close_secret_chat",
                  secret_chat_id: secretChatId,
                  chat_id: chatId,
                });
              }}
            >
              Confirm Shred
            </button>
            <button type="button" className="btn btn-ghost" onClick={() => setShredArmed(false)}>
              Keep Chat
            </button>
          </>
        ) : (
          <button type="button" className="btn btn-danger" onClick={() => setShredArmed(true)}>
            Close &amp; Shred
          </button>
        ))}
    </>
  );
}
