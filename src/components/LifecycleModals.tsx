import { useState } from "react";
import type { Language, Translations } from "../i18n";
import { formatMoney, todayIsoLocal } from "../lib/format";
import type {
  LeaveDebtChoice,
  PausePaidChoice,
  PauseUnpaidChoice,
} from "../lib/types";
import { DatePicker } from "./DatePicker";
import { Modal } from "./Modal";

interface PauseModalProps {
  studentName: string;
  language: Language;
  t: Translations;
  onClose: () => void;
  onConfirm: (payload: {
    pauseDate: string;
    unpaidChoice: PauseUnpaidChoice;
    paidChoice: PausePaidChoice;
    note: string;
  }) => Promise<void>;
}

export function PauseModal({
  studentName,
  language,
  t,
  onClose,
  onConfirm,
}: PauseModalProps) {
  const [date, setDate] = useState(todayIsoLocal());
  const [unpaidChoice, setUnpaidChoice] =
    useState<PauseUnpaidChoice>("keep_as_debt");
  const [paidChoice, setPaidChoice] = useState<PausePaidChoice>("keep_counted");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);

  return (
    <Modal
      title={`${t.lifecycle.pauseTitle} — ${studentName}`}
      closeLabel={t.common.close}
      onClose={onClose}
      maxWidth={520}
    >
      <div className="stack-md">
        <div className="field">
          <label>{t.lifecycle.pauseDate}</label>
          <DatePicker
            value={date}
            onChange={setDate}
            language={language}
            todayLabel={t.common.today}
          />
        </div>

        <div className="field">
          <label>{t.lifecycle.unpaidChoiceLabel}</label>
          <div className="radio-stack">
            <label className="radio-card">
              <input
                type="radio"
                name="unpaid"
                checked={unpaidChoice === "keep_as_debt"}
                onChange={() => setUnpaidChoice("keep_as_debt")}
              />
              <span>{t.lifecycle.keepAsDebt}</span>
            </label>
            <label className="radio-card">
              <input
                type="radio"
                name="unpaid"
                checked={unpaidChoice === "cancel"}
                onChange={() => setUnpaidChoice("cancel")}
              />
              <span>{t.lifecycle.cancelCharge}</span>
            </label>
          </div>
        </div>

        <div className="field">
          <label>{t.lifecycle.paidChoiceLabel}</label>
          <div className="radio-stack">
            <label className="radio-card">
              <input
                type="radio"
                name="paid"
                checked={paidChoice === "keep_counted"}
                onChange={() => setPaidChoice("keep_counted")}
              />
              <span>{t.lifecycle.keepCounted}</span>
            </label>
            <label className="radio-card">
              <input
                type="radio"
                name="paid"
                checked={paidChoice === "convert_to_credit"}
                onChange={() => setPaidChoice("convert_to_credit")}
              />
              <span>{t.lifecycle.convertToCredit}</span>
            </label>
          </div>
        </div>

        <div className="field">
          <label>
            {t.lifecycle.note}{" "}
            <span className="field-hint">({t.common.optional})</span>
          </label>
          <input
            type="text"
            className="input"
            value={note}
            onChange={(e) => setNote(e.target.value)}
          />
        </div>

        <div className="modal-actions">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onClose}
            disabled={busy}
          >
            {t.common.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              try {
                await onConfirm({ pauseDate: date, unpaidChoice, paidChoice, note });
              } finally {
                setBusy(false);
              }
            }}
          >
            {t.common.confirm}
          </button>
        </div>
      </div>
    </Modal>
  );
}

interface SimpleDateModalProps {
  title: string;
  dateLabel: string;
  hint: string;
  language: Language;
  t: Translations;
  onClose: () => void;
  onConfirm: (date: string, note: string) => Promise<void>;
}

export function SimpleDateModal({
  title,
  dateLabel,
  hint,
  language,
  t,
  onClose,
  onConfirm,
}: SimpleDateModalProps) {
  const [date, setDate] = useState(todayIsoLocal());
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);

  return (
    <Modal title={title} closeLabel={t.common.close} onClose={onClose} maxWidth={460}>
      <div className="stack-md">
        <p className="muted-paragraph">{hint}</p>
        <div className="field">
          <label>{dateLabel}</label>
          <DatePicker
            value={date}
            onChange={setDate}
            language={language}
            todayLabel={t.common.today}
          />
        </div>
        <div className="field">
          <label>
            {t.lifecycle.note}{" "}
            <span className="field-hint">({t.common.optional})</span>
          </label>
          <input
            type="text"
            className="input"
            value={note}
            onChange={(e) => setNote(e.target.value)}
          />
        </div>
        <div className="modal-actions">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onClose}
            disabled={busy}
          >
            {t.common.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              try {
                await onConfirm(date, note);
              } finally {
                setBusy(false);
              }
            }}
          >
            {t.common.confirm}
          </button>
        </div>
      </div>
    </Modal>
  );
}

interface LeaveModalProps {
  studentName: string;
  totalPaidCents: number;
  dueCents: number;
  language: Language;
  t: Translations;
  onClose: () => void;
  onConfirm: (payload: {
    leftDate: string;
    reason: string;
    debtChoice: LeaveDebtChoice;
  }) => Promise<void>;
}

export function LeaveModal({
  studentName,
  totalPaidCents,
  dueCents,
  language,
  t,
  onClose,
  onConfirm,
}: LeaveModalProps) {
  const [date, setDate] = useState(todayIsoLocal());
  const [reason, setReason] = useState("");
  const [debtChoice, setDebtChoice] = useState<LeaveDebtChoice>("wait_for_it");
  const [busy, setBusy] = useState(false);

  return (
    <Modal
      title={`${t.lifecycle.leaveTitle} — ${studentName}`}
      closeLabel={t.common.close}
      onClose={onClose}
      maxWidth={500}
    >
      <div className="stack-md">
        <div className="info-line">
          {t.lifecycle.leaveSummary
            .replace("{paid}", formatMoney(totalPaidCents, t.currency))
            .replace("{debt}", formatMoney(dueCents, t.currency))}
        </div>

        <div className="field">
          <label>{t.lifecycle.leaveDate}</label>
          <DatePicker
            value={date}
            onChange={setDate}
            language={language}
            todayLabel={t.common.today}
          />
        </div>

        <div className="field">
          <label>{t.lifecycle.leaveReason}</label>
          <input
            type="text"
            className="input"
            value={reason}
            onChange={(e) => setReason(e.target.value)}
          />
        </div>

        {dueCents > 0 && (
          <div className="field">
            <label>{t.lifecycle.debtChoiceLabel}</label>
            <div className="radio-stack">
              <label className="radio-card">
                <input
                  type="radio"
                  name="leave_debt"
                  checked={debtChoice === "wait_for_it"}
                  onChange={() => setDebtChoice("wait_for_it")}
                />
                <span>{t.lifecycle.waitForIt}</span>
              </label>
              <label className="radio-card">
                <input
                  type="radio"
                  name="leave_debt"
                  checked={debtChoice === "write_off"}
                  onChange={() => setDebtChoice("write_off")}
                />
                <span>{t.lifecycle.writeOff}</span>
              </label>
              <label className="radio-card">
                <input
                  type="radio"
                  name="leave_debt"
                  checked={debtChoice === "cancel"}
                  onChange={() => setDebtChoice("cancel")}
                />
                <span>{t.lifecycle.cancelDebt}</span>
              </label>
            </div>
          </div>
        )}

        <div className="modal-actions">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onClose}
            disabled={busy}
          >
            {t.common.cancel}
          </button>
          <button
            type="button"
            className="btn btn-danger"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              try {
                await onConfirm({ leftDate: date, reason, debtChoice });
              } finally {
                setBusy(false);
              }
            }}
          >
            {t.common.confirm}
          </button>
        </div>
      </div>
    </Modal>
  );
}
