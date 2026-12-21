import { useEffect, useState } from "react";
import { AlertTriangle, ArrowLeft, ArrowRight } from "lucide-react";
import { DatePicker } from "../components/DatePicker";
import type { Language, Translations } from "../i18n";
import { api, isTauriRuntime } from "../lib/api";
import {
  centsToInput,
  cycleFromGrade,
  GRADES_BY_CYCLE,
  parseMadInputToCents,
  todayIsoLocal,
} from "../lib/format";
import type {
  AppSettings,
  CreateStudentInput,
  DuplicateWarning,
  Grade,
  GroupDto,
  StudentInput,
  StudentRow,
} from "../lib/types";

interface StudentFormProps {
  mode: "create" | "edit";
  initial?: StudentRow;
  settings: AppSettings;
  groups: GroupDto[];
  language: Language;
  t: Translations;
  onCancel: () => void;
  onCreate: (input: CreateStudentInput) => Promise<void>;
  onUpdate: (studentId: number, data: StudentInput) => Promise<void>;
}

function defaultFeeForGrade(grade: Grade, settings: AppSettings): number {
  const cycle = cycleFromGrade(grade);
  if (cycle === "primary") return settings.fee_primary_cents;
  if (cycle === "middle") return settings.fee_middle_cents;
  return settings.fee_high_cents;
}

export function StudentForm({
  mode,
  initial,
  settings,
  groups,
  language,
  t,
  onCancel,
  onCreate,
  onUpdate,
}: StudentFormProps) {
  const today = todayIsoLocal();
  const [firstName, setFirstName] = useState(initial?.first_name ?? "");
  const [lastName, setLastName] = useState(initial?.last_name ?? "");
  const [grade, setGrade] = useState<Grade>(initial?.grade ?? "1");
  const [groupId, setGroupId] = useState<string>(
    initial?.group_id ? String(initial.group_id) : ""
  );
  const [studentPhone, setStudentPhone] = useState(
    initial?.student_phone ?? ""
  );
  const [guardianName, setGuardianName] = useState(
    initial?.guardian_name ?? ""
  );
  const [guardianPhone, setGuardianPhone] = useState(
    initial?.guardian_phone ?? ""
  );
  const [whatsapp, setWhatsapp] = useState(initial?.whatsapp ?? "");
  const [isExempt, setIsExempt] = useState(initial?.is_exempt ?? false);
  const [feeTouched, setFeeTouched] = useState(mode === "edit");
  const [feeText, setFeeText] = useState(
    centsToInput(
      initial ? initial.monthly_fee_cents : defaultFeeForGrade("1", settings)
    )
  );
  const [joinedOn, setJoinedOn] = useState(initial?.joined_on ?? today);
  const [billingAnchor, setBillingAnchor] = useState(
    initial?.billing_anchor ?? today
  );
  const [anchorTouched, setAnchorTouched] = useState(mode === "edit");
  const [notes, setNotes] = useState(initial?.notes ?? "");

  // Initial payment question for new (especially historical) students
  const [alreadyPaid, setAlreadyPaid] = useState(false);
  const [initPayAmountText, setInitPayAmountText] = useState(
    centsToInput(
      initial ? initial.monthly_fee_cents : defaultFeeForGrade("1", settings)
    )
  );
  const [initPayDate, setInitPayDate] = useState(today);

  const [duplicates, setDuplicates] = useState<DuplicateWarning[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Sync default cycle fee automatically until user edits the fee manually
  function handleGradeChange(nextGrade: Grade) {
    setGrade(nextGrade);
    if (!feeTouched && !isExempt) {
      const feeStr = centsToInput(defaultFeeForGrade(nextGrade, settings));
      setFeeText(feeStr);
      setInitPayAmountText(feeStr);
    }
  }

  function handleJoinedChange(iso: string) {
    setJoinedOn(iso);
    if (!anchorTouched) {
      setBillingAnchor(iso);
    }
  }

  // Debounced duplicate check via Rust normalizer
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const hasInput =
      (firstName.trim() && lastName.trim()) ||
      studentPhone.trim().length >= 8 ||
      guardianPhone.trim().length >= 8 ||
      whatsapp.trim().length >= 8;
    if (!hasInput) {
      setDuplicates([]);
      return;
    }
    const timer = window.setTimeout(() => {
      api
        .checkDuplicates({
          firstName,
          lastName,
          studentPhone,
          guardianPhone,
          whatsapp,
          excludeId: mode === "edit" && initial ? initial.id : null,
        })
        .then(setDuplicates)
        .catch(() => setDuplicates([]));
    }, 300);
    return () => window.clearTimeout(timer);
  }, [
    firstName,
    lastName,
    studentPhone,
    guardianPhone,
    whatsapp,
    mode,
    initial,
  ]);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!firstName.trim()) {
      setError(t.errors.first_name_required);
      return;
    }
    if (!lastName.trim()) {
      setError(t.errors.last_name_required);
      return;
    }
    if (!studentPhone.trim() && !guardianPhone.trim() && !whatsapp.trim()) {
      setError(t.errors.phone_required);
      return;
    }
    let feeCents = 0;
    if (!isExempt) {
      const parsed = parseMadInputToCents(feeText);
      if (parsed === null || parsed <= 0) {
        setError(t.errors.monthly_fee_required);
        return;
      }
      feeCents = parsed;
    }

    let initAmountCents: number | null = null;
    if (mode === "create" && !isExempt && alreadyPaid) {
      const parsedInit = parseMadInputToCents(initPayAmountText);
      if (parsedInit === null || parsedInit <= 0) {
        setError(t.errors.invalid_amount);
        return;
      }
      initAmountCents = parsedInit;
    }

    const payload: StudentInput = {
      first_name: firstName.trim(),
      last_name: lastName.trim(),
      grade,
      group_id: groupId ? Number(groupId) : null,
      student_phone: studentPhone.trim(),
      guardian_name: guardianName.trim(),
      guardian_phone: guardianPhone.trim(),
      whatsapp: whatsapp.trim(),
      monthly_fee_cents: feeCents,
      is_exempt: isExempt,
      joined_on: joinedOn,
      billing_anchor: billingAnchor,
      notes: notes.trim(),
    };

    setError(null);
    setSaving(true);
    try {
      if (mode === "create") {
        await onCreate({
          data: payload,
          initial_payment_amount_cents: initAmountCents,
          initial_payment_date: initAmountCents ? initPayDate : null,
          initial_payment_note: null,
        });
      } else if (initial) {
        await onUpdate(initial.id, payload);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  const BackIcon = language === "ar" ? ArrowRight : ArrowLeft;

  return (
    <div className="stack-lg">
      <header className="page-header">
        <div className="header-with-back">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onCancel}
          >
            <BackIcon size={19} aria-hidden="true" />
            <span>{t.common.back}</span>
          </button>
          <h1 className="page-title">
            {mode === "create" ? t.form.addTitle : t.form.editTitle}
          </h1>
        </div>
      </header>

      <form className="card stack-md" onSubmit={handleSubmit}>
        {duplicates.length > 0 && (
          <div className="warning-box" role="alert">
            <AlertTriangle size={20} aria-hidden="true" />
            <div>
              <strong>{t.form.duplicateTitle}</strong>
              <ul className="compact-list">
                {duplicates.map((dup) => (
                  <li key={dup.id}>
                    {dup.full_name} — {t.grades[dup.grade as Grade]} (
                    {dup.reason === "both"
                      ? t.form.duplicateReasonBoth
                      : dup.reason === "name"
                      ? t.form.duplicateReasonName
                      : t.form.duplicateReasonPhone}
                    )
                  </li>
                ))}
              </ul>
            </div>
          </div>
        )}

        <div className="form-grid">
          <div className="field">
            <label htmlFor="st-first">
              {t.form.firstName} <span className="req-dot">*</span>
            </label>
            <input
              id="st-first"
              type="text"
              className="input"
              value={firstName}
              onChange={(e) => setFirstName(e.target.value)}
            />
          </div>

          <div className="field">
            <label htmlFor="st-last">
              {t.form.lastName} <span className="req-dot">*</span>
            </label>
            <input
              id="st-last"
              type="text"
              className="input"
              value={lastName}
              onChange={(e) => setLastName(e.target.value)}
            />
          </div>

          <div className="field">
            <label htmlFor="st-grade">
              {t.form.grade} <span className="req-dot">*</span>
            </label>
            <select
              id="st-grade"
              className="select"
              value={grade}
              onChange={(e) => handleGradeChange(e.target.value as Grade)}
            >
              <optgroup label={t.cycles.primary}>
                {GRADES_BY_CYCLE.primary.map((g) => (
                  <option key={g} value={g}>
                    {t.grades[g]}
                  </option>
                ))}
              </optgroup>
              <optgroup label={t.cycles.middle}>
                {GRADES_BY_CYCLE.middle.map((g) => (
                  <option key={g} value={g}>
                    {t.grades[g]}
                  </option>
                ))}
              </optgroup>
              <optgroup label={t.cycles.high}>
                {GRADES_BY_CYCLE.high.map((g) => (
                  <option key={g} value={g}>
                    {t.grades[g]}
                  </option>
                ))}
              </optgroup>
            </select>
          </div>

          <div className="field">
            <label htmlFor="st-group">
              {t.form.group}{" "}
              <span className="field-hint">({t.common.optional})</span>
            </label>
            <select
              id="st-group"
              className="select"
              value={groupId}
              onChange={(e) => setGroupId(e.target.value)}
            >
              <option value="">{t.common.none}</option>
              {groups.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.name}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="form-divider">{t.form.phoneHint}</div>

        <div className="form-grid">
          <div className="field">
            <label htmlFor="st-phone">{t.form.studentPhone}</label>
            <input
              id="st-phone"
              type="tel"
              dir="ltr"
              className="input"
              placeholder="06..."
              value={studentPhone}
              onChange={(e) => setStudentPhone(e.target.value)}
            />
          </div>

          <div className="field">
            <label htmlFor="st-gphone">{t.form.guardianPhone}</label>
            <input
              id="st-gphone"
              type="tel"
              dir="ltr"
              className="input"
              placeholder="06..."
              value={guardianPhone}
              onChange={(e) => setGuardianPhone(e.target.value)}
            />
          </div>

          <div className="field">
            <label htmlFor="st-wa">{t.form.whatsapp}</label>
            <input
              id="st-wa"
              type="tel"
              dir="ltr"
              className="input"
              placeholder="06..."
              value={whatsapp}
              onChange={(e) => setWhatsapp(e.target.value)}
            />
          </div>

          <div className="field">
            <label htmlFor="st-gname">
              {t.form.guardianName}{" "}
              <span className="field-hint">({t.common.optional})</span>
            </label>
            <input
              id="st-gname"
              type="text"
              className="input"
              value={guardianName}
              onChange={(e) => setGuardianName(e.target.value)}
            />
          </div>
        </div>

        <div className="form-grid">
          <div className="field">
            <label htmlFor="st-fee">
              {t.form.monthlyFee}{" "}
              {!isExempt && <span className="req-dot">*</span>}
            </label>
            <input
              id="st-fee"
              type="text"
              inputMode="decimal"
              dir="ltr"
              className="input"
              value={feeText}
              disabled={isExempt}
              onChange={(e) => {
                setFeeTouched(true);
                setFeeText(e.target.value);
                if (!alreadyPaid) setInitPayAmountText(e.target.value);
              }}
            />
          </div>

          <div className="field checkbox-field">
            <label className="checkbox-label">
              <input
                type="checkbox"
                checked={isExempt}
                onChange={(e) => setIsExempt(e.target.checked)}
              />
              <span>{t.form.isExempt}</span>
            </label>
          </div>

          <div className="field">
            <label htmlFor="st-joined">{t.form.joinedOn}</label>
            <DatePicker
              id="st-joined"
              value={joinedOn}
              onChange={handleJoinedChange}
              language={language}
              todayLabel={t.common.today}
            />
          </div>

          <div className="field">
            <label htmlFor="st-anchor">{t.form.billingAnchor}</label>
            <DatePicker
              id="st-anchor"
              value={billingAnchor}
              onChange={(iso) => {
                setAnchorTouched(true);
                setBillingAnchor(iso);
              }}
              language={language}
              todayLabel={t.common.today}
            />
            <span className="field-hint">{t.form.billingAnchorHint}</span>
          </div>
        </div>

        {mode === "create" && !isExempt && (
          <div className="highlight-box stack-sm">
            <label className="checkbox-label">
              <input
                type="checkbox"
                checked={alreadyPaid}
                onChange={(e) => {
                  setAlreadyPaid(e.target.checked);
                  if (e.target.checked) setInitPayAmountText(feeText);
                }}
              />
              <strong>{t.form.alreadyPaidCurrent}</strong>
            </label>

            {alreadyPaid && (
              <div className="form-grid">
                <div className="field">
                  <label htmlFor="init-pay-amt">
                    {t.form.initialPaymentAmount}
                  </label>
                  <input
                    id="init-pay-amt"
                    type="text"
                    inputMode="decimal"
                    dir="ltr"
                    className="input"
                    value={initPayAmountText}
                    onChange={(e) => setInitPayAmountText(e.target.value)}
                  />
                </div>
                <div className="field">
                  <label htmlFor="init-pay-date">
                    {t.form.initialPaymentDate}
                  </label>
                  <DatePicker
                    id="init-pay-date"
                    value={initPayDate}
                    onChange={setInitPayDate}
                    language={language}
                    todayLabel={t.common.today}
                  />
                </div>
              </div>
            )}
          </div>
        )}

        <div className="field">
          <label htmlFor="st-notes">
            {t.form.notes}{" "}
            <span className="field-hint">({t.common.optional})</span>
          </label>
          <textarea
            id="st-notes"
            className="textarea"
            rows={2}
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
          />
        </div>

        {error && <div className="error-box">{error}</div>}

        <div className="modal-actions">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onCancel}
            disabled={saving}
          >
            {t.common.cancel}
          </button>
          <button
            type="submit"
            className="btn btn-primary btn-lg"
            disabled={saving}
          >
            {t.common.save}
          </button>
        </div>
      </form>
    </div>
  );
}
