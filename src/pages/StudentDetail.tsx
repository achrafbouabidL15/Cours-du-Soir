import { useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Ban,
  Edit3,
  MessageCircle,
  PauseCircle,
  PlayCircle,
  RotateCcw,
  UserMinus,
  Wallet,
} from "lucide-react";
import {
  LeaveModal,
  PauseModal,
  SimpleDateModal,
} from "../components/LifecycleModals";
import { Modal } from "../components/Modal";
import { StatusBadge } from "../components/StatusBadge";
import type { Language, Translations } from "../i18n";
import { formatIsoToDmy, formatMoney, mapErrorKey } from "../lib/format";
import type {
  LeaveDebtChoice,
  PausePaidChoice,
  PauseUnpaidChoice,
  StudentDetail,
  StudentListItem,
} from "../lib/types";

interface StudentDetailProps {
  detail: StudentDetail;
  language: Language;
  t: Translations;
  onBack: () => void;
  onEdit: () => void;
  onPay: (item: StudentListItem) => void;
  onWhatsApp: () => void;
  onVoidPayment: (paymentId: number, reason: string) => Promise<void>;
  onPause: (payload: {
    pauseDate: string;
    unpaidChoice: PauseUnpaidChoice;
    paidChoice: PausePaidChoice;
    note: string;
  }) => Promise<void>;
  onResume: (resumeDate: string, note: string) => Promise<void>;
  onLeave: (payload: {
    leftDate: string;
    reason: string;
    debtChoice: LeaveDebtChoice;
  }) => Promise<void>;
  onRestore: (restoreDate: string, note: string) => Promise<void>;
}

export function StudentDetail({
  detail,
  language,
  t,
  onBack,
  onEdit,
  onPay,
  onWhatsApp,
  onVoidPayment,
  onPause,
  onResume,
  onLeave,
  onRestore,
}: StudentDetailProps) {
  const { student: s, summary, charges, payments, status_events } = detail;
  const [voidTarget, setVoidTarget] = useState<number | null>(null);
  const [voidReason, setVoidReason] = useState("");
  const [voidError, setVoidError] = useState<string | null>(null);
  const [voidBusy, setVoidBusy] = useState(false);
  const [lifecycleModal, setLifecycleModal] = useState<
    "pause" | "resume" | "leave" | "restore" | null
  >(null);

  const BackIcon = language === "ar" ? ArrowRight : ArrowLeft;
  const listItem: StudentListItem = {
    student: s,
    summary,
    preferred_whatsapp: detail.preferred_whatsapp,
  };

  async function handleConfirmVoid() {
    if (voidTarget === null) return;
    if (!voidReason.trim()) {
      setVoidError(t.errors.void_reason_required);
      return;
    }
    setVoidError(null);
    setVoidBusy(true);
    try {
      await onVoidPayment(voidTarget, voidReason.trim());
      setVoidTarget(null);
      setVoidReason("");
    } catch (err) {
      setVoidError(mapErrorKey(err, t.errors));
    } finally {
      setVoidBusy(false);
    }
  }

  return (
    <div className="stack-lg">
      <header className="page-header">
        <div className="header-with-back">
          <button type="button" className="btn btn-secondary" onClick={onBack}>
            <BackIcon size={19} aria-hidden="true" />
            <span>{t.common.back}</span>
          </button>
          <div>
            <h1 className="page-title">
              {s.first_name} {s.last_name}
            </h1>
            <div className="header-badges">
              <StatusBadge status={summary.payment_status} t={t} />
              <span className="meta-chip">{t.grades[s.grade]}</span>
              {s.group_name && <span className="meta-chip">{s.group_name}</span>}
            </div>
          </div>
        </div>

        <div className="action-group">
          {!s.is_exempt && (
            <button
              type="button"
              className="btn btn-primary btn-lg"
              onClick={() => onPay(listItem)}
            >
              <Wallet size={20} aria-hidden="true" />
              <span>{t.common.pay}</span>
            </button>
          )}
          <button type="button" className="btn btn-secondary" onClick={onEdit}>
            <Edit3 size={19} aria-hidden="true" />
            <span>{t.common.edit}</span>
          </button>
          {detail.preferred_whatsapp && (
            <button
              type="button"
              className="btn btn-whatsapp"
              onClick={onWhatsApp}
            >
              <MessageCircle size={19} aria-hidden="true" />
              <span>{t.common.whatsapp}</span>
            </button>
          )}
        </div>
      </header>

      <section className="kpi-grid">
        <div className="kpi-card">
          <div className="kpi-body">
            <span className="kpi-label">{t.detail.totalPaidSinceJoin}</span>
            <span className="kpi-value">
              {formatMoney(summary.total_paid_cents, t.currency)}
            </span>
          </div>
        </div>
        <div className={`kpi-card ${summary.due_cents > 0 ? "kpi-danger" : ""}`}>
          <div className="kpi-body">
            <span className="kpi-label">{t.detail.currentDebt}</span>
            <span className="kpi-value">
              {formatMoney(summary.due_cents, t.currency)}
            </span>
          </div>
        </div>
        <div className="kpi-card">
          <div className="kpi-body">
            <span className="kpi-label">{t.detail.credit}</span>
            <span className="kpi-value">
              {formatMoney(summary.credit_cents, t.currency)}
            </span>
          </div>
        </div>
        <div className="kpi-card">
          <div className="kpi-body">
            <span className="kpi-label">{t.detail.paidUntil}</span>
            <span className="kpi-value" dir="ltr">
              {summary.paid_until ? formatIsoToDmy(summary.paid_until) : "—"}
            </span>
          </div>
        </div>
      </section>

      <section className="card">
        <h2 className="section-title">{t.detail.infoSection}</h2>
        <div className="info-grid">
          <div>
            <span className="info-label">{t.form.monthlyFee}</span>
            <strong>
              {s.is_exempt
                ? t.status.exempt
                : formatMoney(s.monthly_fee_cents, t.currency)}
            </strong>
          </div>
          <div>
            <span className="info-label">{t.form.joinedOn}</span>
            <strong dir="ltr">{formatIsoToDmy(s.joined_on)}</strong>
          </div>
          <div>
            <span className="info-label">{t.form.billingAnchor}</span>
            <strong dir="ltr">{formatIsoToDmy(s.billing_anchor)}</strong>
          </div>
          <div>
            <span className="info-label">{t.form.studentPhone}</span>
            <strong dir="ltr">{s.student_phone || "—"}</strong>
          </div>
          <div>
            <span className="info-label">{t.form.guardianPhone}</span>
            <strong dir="ltr">{s.guardian_phone || "—"}</strong>
          </div>
          {s.guardian_name && (
            <div>
              <span className="info-label">{t.form.guardianName}</span>
              <strong>{s.guardian_name}</strong>
            </div>
          )}
          {s.whatsapp && (
            <div>
              <span className="info-label">{t.form.whatsapp}</span>
              <strong dir="ltr">{s.whatsapp}</strong>
            </div>
          )}
          {s.status === "left" && (
            <>
              <div>
                <span className="info-label">{t.left.colLeftOn}</span>
                <strong dir="ltr">{formatIsoToDmy(s.left_on)}</strong>
              </div>
              <div>
                <span className="info-label">{t.left.colReason}</span>
                <strong>{s.leave_reason || "—"}</strong>
              </div>
            </>
          )}
          {s.notes && (
            <div className="info-wide">
              <span className="info-label">{t.form.notes}</span>
              <div>{s.notes}</div>
            </div>
          )}
        </div>
        <div className="phase-note-actions">
          {s.status === "active" && (
            <>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => setLifecycleModal("pause")}
              >
                <PauseCircle size={18} aria-hidden="true" />
                <span>{t.detail.pauseAction}</span>
              </button>
              <button
                type="button"
                className="btn btn-danger-outline"
                onClick={() => setLifecycleModal("leave")}
              >
                <UserMinus size={18} aria-hidden="true" />
                <span>{t.detail.leaveAction}</span>
              </button>
            </>
          )}
          {s.status === "paused" && (
            <>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => setLifecycleModal("resume")}
              >
                <PlayCircle size={18} aria-hidden="true" />
                <span>{t.detail.resumeAction}</span>
              </button>
              <button
                type="button"
                className="btn btn-danger-outline"
                onClick={() => setLifecycleModal("leave")}
              >
                <UserMinus size={18} aria-hidden="true" />
                <span>{t.detail.leaveAction}</span>
              </button>
            </>
          )}
          {s.status === "left" && (
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => setLifecycleModal("restore")}
            >
              <RotateCcw size={18} aria-hidden="true" />
              <span>{t.detail.restoreAction}</span>
            </button>
          )}
        </div>
      </section>

      <section className="card table-card">
        <div className="section-header-padded">
          <h2 className="section-title">{t.detail.chargesSection}</h2>
        </div>
        {charges.length === 0 ? (
          <div className="empty-state">{t.detail.noCharges}</div>
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>{t.detail.colPeriod}</th>
                  <th>{t.detail.colAmount}</th>
                  <th>{t.detail.colPaid}</th>
                  <th>{t.detail.colRemaining}</th>
                  <th>{t.detail.colPaidOn}</th>
                  <th>{t.detail.colState}</th>
                </tr>
              </thead>
              <tbody>
                {charges.map((ch) => (
                  <tr key={ch.id}>
                    <td dir="ltr">
                      {formatIsoToDmy(ch.period_start)} –{" "}
                      {formatIsoToDmy(ch.period_end)}
                    </td>
                    <td>{formatMoney(ch.amount_cents, t.currency)}</td>
                    <td>{formatMoney(ch.paid_cents, t.currency)}</td>
                    <td className={ch.remaining_cents > 0 ? "text-danger font-semibold" : ""}>
                      {formatMoney(ch.remaining_cents, t.currency)}
                    </td>
                    <td dir="ltr">
                      {ch.last_paid_on ? formatIsoToDmy(ch.last_paid_on) : "—"}
                    </td>
                    <td>
                      <span className={`pill-state pill-${ch.state}`}>
                        {t.chargeState[ch.state]}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      <section className="card table-card">
        <div className="section-header-padded">
          <h2 className="section-title">{t.detail.paymentsSection}</h2>
        </div>
        {payments.length === 0 ? (
          <div className="empty-state">{t.detail.noPayments}</div>
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>{t.detail.colPaidOn}</th>
                  <th>{t.detail.colAmount}</th>
                  <th>{t.detail.colNote}</th>
                  <th>{t.detail.colState}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {payments.map((p) => {
                  const isVoided = p.voided_on !== null;
                  return (
                    <tr key={p.id} className={isVoided ? "row-voided" : ""}>
                      <td dir="ltr">{formatIsoToDmy(p.paid_on)}</td>
                      <td className={isVoided ? "line-through" : "font-semibold"}>
                        {formatMoney(p.amount_cents, t.currency)}
                      </td>
                      <td>
                        {p.note || "—"}
                        {isVoided && p.void_reason && (
                          <div className="cell-sub text-danger">
                            {t.detail.voidedTag}: {p.void_reason}
                          </div>
                        )}
                      </td>
                      <td>
                        {isVoided ? (
                          <span className="pill-state pill-cancelled">
                            {t.detail.voidedTag}
                          </span>
                        ) : (
                          <span className="pill-state pill-paid-ok">
                            {t.status.paid}
                          </span>
                        )}
                      </td>
                      <td className="cell-actions">
                        {!isVoided && (
                          <button
                            type="button"
                            className="btn btn-danger-outline btn-sm"
                            onClick={() => {
                              setVoidTarget(p.id);
                              setVoidReason("");
                              setVoidError(null);
                            }}
                          >
                            <Ban size={16} aria-hidden="true" />
                            <span>{t.detail.voidPayment}</span>
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {status_events.length > 0 && (
        <section className="card">
          <h2 className="section-title">{t.detail.eventsSection}</h2>
          <ul className="timeline-list">
            {status_events.map((ev) => (
              <li key={ev.id} className="timeline-item">
                <strong dir="ltr">{formatIsoToDmy(ev.date)}</strong>
                <span>
                  {t.events[ev.event_type as keyof typeof t.events] ??
                    ev.event_type}
                </span>
                {ev.note && <span className="cell-sub">— {ev.note}</span>}
              </li>
            ))}
          </ul>
        </section>
      )}

      {voidTarget !== null && (
        <Modal
          title={t.detail.voidModalTitle}
          closeLabel={t.common.close}
          onClose={() => setVoidTarget(null)}
          maxWidth={460}
        >
          <div className="stack-md">
            <p className="muted-paragraph">{t.detail.voidModalDesc}</p>
            <div className="field">
              <input
                type="text"
                className="input"
                placeholder={t.detail.voidReasonPlaceholder}
                value={voidReason}
                onChange={(e) => setVoidReason(e.target.value)}
                autoFocus
              />
            </div>
            {voidError && <div className="error-box">{voidError}</div>}
            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => setVoidTarget(null)}
                disabled={voidBusy}
              >
                {t.common.cancel}
              </button>
              <button
                type="button"
                className="btn btn-danger"
                onClick={handleConfirmVoid}
                disabled={voidBusy}
              >
                {t.common.confirm}
              </button>
            </div>
          </div>
        </Modal>
      )}

      {lifecycleModal === "pause" && (
        <PauseModal
          studentName={`${s.first_name} ${s.last_name}`}
          language={language}
          t={t}
          onClose={() => setLifecycleModal(null)}
          onConfirm={async (payload) => {
            await onPause(payload);
            setLifecycleModal(null);
          }}
        />
      )}

      {lifecycleModal === "resume" && (
        <SimpleDateModal
          title={`${t.lifecycle.resumeTitle} — ${s.first_name} ${s.last_name}`}
          dateLabel={t.lifecycle.resumeDate}
          hint={t.lifecycle.resumeHint}
          language={language}
          t={t}
          onClose={() => setLifecycleModal(null)}
          onConfirm={async (date, note) => {
            await onResume(date, note);
            setLifecycleModal(null);
          }}
        />
      )}

      {lifecycleModal === "leave" && (
        <LeaveModal
          studentName={`${s.first_name} ${s.last_name}`}
          totalPaidCents={summary.total_paid_cents}
          dueCents={summary.due_cents}
          language={language}
          t={t}
          onClose={() => setLifecycleModal(null)}
          onConfirm={async (payload) => {
            await onLeave(payload);
            setLifecycleModal(null);
          }}
        />
      )}

      {lifecycleModal === "restore" && (
        <SimpleDateModal
          title={`${t.lifecycle.restoreTitle} — ${s.first_name} ${s.last_name}`}
          dateLabel={t.lifecycle.restoreDate}
          hint={t.lifecycle.restoreHint}
          language={language}
          t={t}
          onClose={() => setLifecycleModal(null)}
          onConfirm={async (date, note) => {
            await onRestore(date, note);
            setLifecycleModal(null);
          }}
        />
      )}
    </div>
  );
}
