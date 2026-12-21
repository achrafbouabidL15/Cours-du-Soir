import { useState } from "react";
import { KeyRound, Lock } from "lucide-react";
import type { Translations } from "../i18n";
import { api } from "../lib/api";

interface PinLockScreenProps {
  t: Translations;
  onUnlocked: () => void;
}

export function PinLockScreen({ t, onUnlocked }: PinLockScreenProps) {
  const [mode, setMode] = useState<"pin" | "recovery">("pin");
  const [pin, setPin] = useState("");
  const [recovery, setRecovery] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function handleUnlockPin(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const ok = await api.verifyPin(pin);
      if (ok) {
        onUnlocked();
      } else {
        setError(t.pin.wrongPin);
      }
    } catch {
      setError(t.pin.wrongPin);
    } finally {
      setBusy(false);
    }
  }

  async function handleRecover(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await api.recoverPin(recovery);
      onUnlocked();
    } catch {
      setError(t.pin.wrongRecovery);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="onboarding-shell">
      <div className="onboarding-card" style={{ maxWidth: 440 }}>
        <div className="stack-md">
          <div className="lock-icon-wrap" aria-hidden="true">
            {mode === "pin" ? <Lock size={30} /> : <KeyRound size={30} />}
          </div>
          <h1 className="hero-title" style={{ textAlign: "center" }}>
            {mode === "pin" ? t.pin.title : t.pin.recoveryTitle}
          </h1>
          {mode === "recovery" && (
            <p className="muted-paragraph" style={{ textAlign: "center" }}>
              {t.pin.recoveryDesc}
            </p>
          )}

          {mode === "pin" ? (
            <form className="stack-md" onSubmit={handleUnlockPin}>
              <input
                type="password"
                inputMode="numeric"
                className="input input-lg"
                dir="ltr"
                style={{ textAlign: "center", letterSpacing: "0.25em" }}
                placeholder={t.pin.placeholder}
                value={pin}
                onChange={(e) => setPin(e.target.value)}
                autoFocus
              />
              {error && <div className="error-box">{error}</div>}
              <button
                type="submit"
                className="btn btn-primary btn-lg"
                disabled={busy || pin.length < 4}
              >
                {t.pin.unlock}
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => {
                  setMode("recovery");
                  setError(null);
                }}
              >
                {t.pin.forgot}
              </button>
            </form>
          ) : (
            <form className="stack-md" onSubmit={handleRecover}>
              <input
                type="text"
                className="input input-lg"
                dir="ltr"
                style={{ textAlign: "center", letterSpacing: "0.1em" }}
                placeholder={t.pin.recoveryPlaceholder}
                value={recovery}
                onChange={(e) => setRecovery(e.target.value)}
                autoFocus
              />
              {error && <div className="error-box">{error}</div>}
              <button
                type="submit"
                className="btn btn-primary btn-lg"
                disabled={busy || recovery.trim().length < 4}
              >
                {t.pin.resetBtn}
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => {
                  setMode("pin");
                  setError(null);
                }}
              >
                {t.pin.backToPin}
              </button>
            </form>
          )}
        </div>
      </div>
    </div>
  );
}
