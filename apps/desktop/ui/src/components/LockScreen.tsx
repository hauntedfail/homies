import { useState, type FormEvent } from "react";
import type { CoreCommand } from "../types/core";
import { HomiesMark } from "./HomiesMark";

interface LockScreenProps {
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function LockScreen({ onDispatch }: LockScreenProps) {
  const [passcode, setPasscode] = useState("");
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!passcode.trim() || submitting) return;
    setSubmitting(true);
    try {
      await onDispatch({ command: "unlock_with_passcode", passcode });
      setPasscode("");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <main className="gate-screen" aria-label="Application lock screen">
      <section className="gate-card">
        <div className="row">
          <HomiesMark size={40} />
          <div>
            <h1 className="pane-title">Homies Locked</h1>
            <div className="pane-subtitle">Passcode required to decrypt local chat index</div>
          </div>
        </div>

        <div className="banner-alert banner-warn" role="status">
          <span>
            Secret Chat media cache was securely wiped on lock. Enter your local passcode to restore access.
          </span>
        </div>

        <form className="stack" onSubmit={handleSubmit}>
          <label htmlFor="homies-unlock-passcode" className="pane-subtitle">
            Local Passcode
          </label>
          <input
            id="homies-unlock-passcode"
            className="input"
            type="password"
            autoComplete="current-password"
            placeholder="Enter local passcode"
            value={passcode}
            onChange={(e) => setPasscode(e.target.value)}
          />
          <button type="submit" className="btn btn-accent" disabled={submitting || !passcode.trim()}>
            {submitting ? "Unlocking..." : "Unlock Homies"}
          </button>
        </form>
      </section>
    </main>
  );
}
