import { createPortal } from "react-dom";
import type { SecretChatFingerprint } from "../types/core";

interface SecretFingerprintModalProps {
  secretChatId: number | null;
  fingerprint: SecretChatFingerprint | null;
  onClose: () => void;
}

export function SecretFingerprintModal({
  secretChatId,
  fingerprint,
  onClose,
}: SecretFingerprintModalProps) {
  if (secretChatId === null || !fingerprint) return null;

  const cells = fingerprint.grid_4x4.flat();

  return createPortal(
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Secret Chat Encryption Key Fingerprint"
      onClick={onClose}
    >
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="row-between">
          <div>
            <h2 className="pane-title">Encryption Key Verification</h2>
            <div className="pane-subtitle">
              Secret Chat #{secretChatId} ({fingerprint.key_byte_len} bytes)
            </div>
          </div>
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Close
          </button>
        </div>

        <div className="row" style={{ alignItems: "flex-start", gap: 16 }}>
          <div className="fp-grid" data-testid="secret-fingerprint-grid" aria-label="4x4 key grid">
            {cells.map((tone, idx) => (
              <div
                key={idx}
                className={`fp-cell tone-${Math.min(3, Math.max(0, tone))}`}
                data-testid="fingerprint-cell"
                data-tone={tone}
              />
            ))}
          </div>

          <div className="stack" style={{ flex: 1 }}>
            <span className="pane-subtitle">Grouped Hexadecimal Digest</span>
            <div className="fp-hex" data-testid="secret-fingerprint-hex">
              {fingerprint.hex_grouped}
            </div>
            <span className="pane-subtitle">
              Compare this 4x4 geometric pattern and hex digest with your peer out-of-band.
            </span>
          </div>
        </div>

        <div className="banner-alert banner-warn" role="note">
          <span>{fingerprint.single_device_notice}</span>
        </div>
      </div>
    </div>,
    document.body,
  );
}
