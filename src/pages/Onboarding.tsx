import { useState } from "react";
import { BookOpen, Check } from "lucide-react";
import type { Language, Translations } from "../i18n";
import { centsToInput, parseMadInputToCents } from "../lib/format";
import type { AppSettings } from "../lib/types";

interface OnboardingProps {
  settings: AppSettings;
  language: Language;
  t: Translations;
  onSelectLanguage: (lang: Language) => Promise<void>;
  onSaveFees: (primary: number, middle: number, high: number) => Promise<void>;
  onFinish: (addFirstStudent: boolean) => Promise<void>;
}

export function Onboarding({
  settings,
  language,
  t,
  onSelectLanguage,
  onSaveFees,
  onFinish,
}: OnboardingProps) {
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [primaryText, setPrimaryText] = useState(
    centsToInput(settings.fee_primary_cents)
  );
  const [middleText, setMiddleText] = useState(
    centsToInput(settings.fee_middle_cents)
  );
  const [highText, setHighText] = useState(
    centsToInput(settings.fee_high_cents)
  );
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function handleNextFees() {
    const p = parseMadInputToCents(primaryText);
    const m = parseMadInputToCents(middleText);
    const h = parseMadInputToCents(highText);
    if (p === null || m === null || h === null) {
      setError(t.errors.invalid_amount);
      return;
    }
    setError(null);
    setBusy(true);
    try {
      await onSaveFees(p, m, h);
      setStep(3);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="onboarding-shell">
      <div className="onboarding-card">
        <div className="brand onboarding-brand">
          <div className="brand-mark" aria-hidden="true">
            <BookOpen size={26} />
          </div>
          <div className="brand-text">
            <span className="brand-title">{t.appName}</span>
            <span className="brand-subtitle">{t.appSubtitle}</span>
          </div>
        </div>

        <div className="step-dots" aria-label={`Step ${step} / 3`}>
          {[1, 2, 3].map((n) => (
            <span
              key={n}
              className={`step-dot ${step >= n ? "active" : ""}`}
            />
          ))}
        </div>

        {step === 1 && (
          <div className="stack-md">
            <h1 className="hero-title">{t.onboarding.stepLanguageTitle}</h1>
            <p className="muted-paragraph">{t.onboarding.stepLanguageDesc}</p>

            <div className="choice-grid">
              <button
                type="button"
                className={`choice-card ${language === "ar" ? "selected" : ""}`}
                onClick={() => onSelectLanguage("ar")}
              >
                <span>{t.onboarding.arabic}</span>
                {language === "ar" && <Check size={20} />}
              </button>
              <button
                type="button"
                className={`choice-card ${language === "fr" ? "selected" : ""}`}
                onClick={() => onSelectLanguage("fr")}
              >
                <span>{t.onboarding.french}</span>
                {language === "fr" && <Check size={20} />}
              </button>
            </div>

            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-primary btn-lg"
                onClick={() => setStep(2)}
              >
                {t.common.next}
              </button>
            </div>
          </div>
        )}

        {step === 2 && (
          <div className="stack-md">
            <h1 className="hero-title">{t.onboarding.stepFeesTitle}</h1>
            <p className="muted-paragraph">{t.onboarding.stepFeesDesc}</p>

            <div className="field">
              <label htmlFor="fee-primary">
                {t.cycles.primary} ({t.currency})
              </label>
              <input
                id="fee-primary"
                type="text"
                inputMode="decimal"
                className="input"
                dir="ltr"
                value={primaryText}
                onChange={(e) => setPrimaryText(e.target.value)}
              />
            </div>

            <div className="field">
              <label htmlFor="fee-middle">
                {t.cycles.middle} ({t.currency})
              </label>
              <input
                id="fee-middle"
                type="text"
                inputMode="decimal"
                className="input"
                dir="ltr"
                value={middleText}
                onChange={(e) => setMiddleText(e.target.value)}
              />
            </div>

            <div className="field">
              <label htmlFor="fee-high">
                {t.cycles.high} ({t.currency})
              </label>
              <input
                id="fee-high"
                type="text"
                inputMode="decimal"
                className="input"
                dir="ltr"
                value={highText}
                onChange={(e) => setHighText(e.target.value)}
              />
            </div>

            {error && <div className="error-box">{error}</div>}

            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => setStep(1)}
              >
                {t.common.back}
              </button>
              <button
                type="button"
                className="btn btn-primary btn-lg"
                onClick={handleNextFees}
                disabled={busy}
              >
                {t.common.next}
              </button>
            </div>
          </div>
        )}

        {step === 3 && (
          <div className="stack-md">
            <h1 className="hero-title">{t.onboarding.stepFirstStudentTitle}</h1>
            <p className="muted-paragraph">{t.onboarding.stepFirstStudentDesc}</p>

            <div className="modal-actions onboarding-final-actions">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => setStep(2)}
              >
                {t.common.back}
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => onFinish(false)}
              >
                {t.onboarding.finishSkip}
              </button>
              <button
                type="button"
                className="btn btn-primary btn-lg"
                onClick={() => onFinish(true)}
              >
                {t.onboarding.addNow}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
