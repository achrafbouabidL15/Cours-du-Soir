import { useState } from "react";
import { CheckCircle2, MessageCircle } from "lucide-react";
import type { Language, Translations } from "../i18n";
import { api } from "../lib/api";
import {
  centsToInput,
  formatIsoToDmy,
  formatMoney,
  parseMadInputToCents,
  todayIsoLocal,
} from "../lib/format";
import type { RecordPaymentResult, StudentListItem } from "../lib/types";
import { DatePicker } from "./DatePicker";
import { Modal } from "./Modal";

interface PaymentModalProps {
  item: StudentListItem;
  language: Language;
  t: Translations;
  onClose: () => void;
  onRecorded: (result: RecordPaymentResult, paidCents: number) => void;
  onError: (err: unknown) => void;
  onWhatsAppOpened: () => void;
}

export function PaymentModal({
  item,
  language,
  t,
  onClose,
  onRecorded,
  onError,
  onWhatsAppOpened,
}: PaymentModalProps) {
  const defaultCents =
    item.summary.due_cents > 0
      ? item.summary.due_cents
      : item.student.monthly_fee_cents;

  const [amountText, setAmountText] = useState(
    defaultCents > 0 ? centsToInput(defaultCents) : ""
  );
  const [paidOn, setPaidOn] = useState(todayIsoLocal());
  const [note, setNote] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [done, setDone] = useState<{
    result: RecordPaymentResult;
    paidCents: number;
  } | null>(null);

  const fullName = `${item.student.first_name} ${item.student.last_name}`;

  async function handleConfirm() {
    const cents = parseMadInputToCents(amountText);
    if (cents === null || cents <= 0) {
      setLocalError(t.errors.invalid_amount);
      return;
    }
    setLocalError(null);
    setSubmitting(true);
    try {
      const result = await api.recordPayment({
        student_id: item.student.id,
        amount_cents: cents,
        paid_on: paidOn,
        note,
      });
      setDone({ result, paidCents: cents });
      onRecorded(result, cents);
    } catch (err) {
      onError(err);
    } finally {
      setSubmitting(false);
    }
  }

  async function handleSendReceipt() {
    if (!done) return;
    try {
      await api.openWhatsApp(item.student.id, "receipt", done.paidCents);
      onWhatsAppOpened();
    } catch (err) {
      onError(err);
    }
  }

  return (
    <Modal
      title={done ? t.paymentModal.successTitle : `${t.paymentModal.title} — ${fullName}`}
      closeLabel={t.common.close}
      onClose={onClose}
      maxWidth={480}
    >
      {done ? (
        <div className="stack-md">
          <div className="success-banner">
            <CheckCircle2 size={24} aria-hidden="true" />
            <div>
              <strong>{formatMoney(done.paidCents, t.currency)}</strong>
              <div>{fullName}</div>
            </div>
          </div>

          {done.result.detail.summary.paid_until && (
            <div className="info-line">
              {t.students.paidUntil.replace(
                "{date}",
                formatIsoToDmy(done.result.detail.summary.paid_until)
              )}
            </div>
          )}

          {done.result.detail.summary.credit_cents > 0 && (
            <div className="info-line">
              {t.students.creditBalance.replace(
                "{amount}",
                formatMoney(done.result.detail.summary.credit_cents, t.currency)
              )}
            </div>
          )}

          {done.result.detail.summary.due_cents > 0 && (
            <div className="info-line text-danger">
              {t.students.owedAmount.replace(
                "{amount}",
                formatMoney(done.result.detail.summary.due_cents, t.currency)
              )}
            </div>
          )}

          <div className="modal-actions">
            {item.preferred_whatsapp && (
              <button
                type="button"
                className="btn btn-whatsapp"
                onClick={handleSendReceipt}
              >
                <MessageCircle size={19} aria-hidden="true" />
                <span>{t.paymentModal.sendReceiptWa}</span>
              </button>
            )}
            <button type="button" className="btn btn-primary" onClick={onClose}>
              {t.common.close}
            </button>
          </div>
        </div>
      ) : (
        <div className="stack-md">
          <div className="field">
            <label htmlFor="pay-amount">{t.paymentModal.amountLabel}</label>
            <input
              id="pay-amount"
              type="text"
              inputMode="decimal"
              className="input input-lg"
              value={amountText}
              onChange={(e) => setAmountText(e.target.value)}
              dir="ltr"
              autoFocus
            />
          </div>

          <div className="field">
            <label htmlFor="pay-date">{t.paymentModal.dateLabel}</label>
            <DatePicker
              id="pay-date"
              value={paidOn}
              onChange={setPaidOn}
              language={language}
              todayLabel={t.common.today}
            />
          </div>

          <div className="field">
            <label htmlFor="pay-note">
              {t.paymentModal.noteLabel}{" "}
              <span className="field-hint">({t.common.optional})</span>
            </label>
            <input
              id="pay-note"
              type="text"
              className="input"
              placeholder={t.paymentModal.notePlaceholder}
              value={note}
              onChange={(e) => setNote(e.target.value)}
            />
          </div>

          {localError && <div className="error-box">{localError}</div>}

          <div className="modal-actions">
            <button
              type="button"
              className="btn btn-secondary"
              onClick={onClose}
              disabled={submitting}
            >
              {t.common.cancel}
            </button>
            <button
              type="button"
              className="btn btn-primary btn-lg"
              onClick={handleConfirm}
              disabled={submitting}
            >
              {t.paymentModal.confirmPay}
            </button>
          </div>
        </div>
      )}
    </Modal>
  );
}
