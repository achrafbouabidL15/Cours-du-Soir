import {
  AlertCircle,
  AlertTriangle,
  Banknote,
  CheckCircle2,
  Clock,
  MessageCircle,
  Plus,
  Users,
  Wallet,
} from "lucide-react";
import type { Translations } from "../i18n";
import { formatIsoToDmy, formatMoney } from "../lib/format";
import type { DashboardData, StudentListItem } from "../lib/types";

interface DashboardProps {
  data: DashboardData;
  backupReminderDays: number | null;
  t: Translations;
  onNewStudent: () => void;
  onOpenStudent: (id: number) => void;
  onPayStudent: (item: StudentListItem) => void;
  onWhatsAppReminder: (item: StudentListItem) => void;
  onOpenSettings: () => void;
}

export function Dashboard({
  data,
  backupReminderDays,
  t,
  onNewStudent,
  onOpenStudent,
  onPayStudent,
  onWhatsAppReminder,
  onOpenSettings,
}: DashboardProps) {
  return (
    <div className="stack-lg">
      <header className="page-header">
        <div>
          <h1 className="page-title">{t.nav.dashboard}</h1>
          <div className="page-subtitle" dir="ltr">
            {formatIsoToDmy(data.today)}
          </div>
        </div>
        <button
          type="button"
          className="btn btn-primary btn-lg"
          onClick={onNewStudent}
        >
          <Plus size={22} aria-hidden="true" />
          <span>{t.common.newStudent.replace(/^\+\s*/, "")}</span>
        </button>
      </header>

      {backupReminderDays !== null && (
        <div className="info-banner-soft" style={{ justifyContent: "space-between", flexWrap: "wrap" }}>
          <span style={{ display: "inline-flex", alignItems: "center", gap: 10 }}>
            <AlertTriangle size={20} aria-hidden="true" />
            <span>
              {t.dashboard.backupReminder.replace("{n}", String(backupReminderDays))}
            </span>
          </span>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={onOpenSettings}
          >
            {t.dashboard.backupNow}
          </button>
        </div>
      )}

      {data.absence_alerts.length > 0 && (
        <section className="warning-box stack-sm" role="alert">
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <AlertTriangle size={20} aria-hidden="true" />
            <strong>{t.dashboard.absenceAlertTitle}</strong>
          </div>
          <div className="alert-chips">
            {data.absence_alerts.map((al) => (
              <button
                key={al.student_id}
                type="button"
                className="alert-chip-btn"
                onClick={() => onOpenStudent(al.student_id)}
              >
                <span>{al.full_name}</span>
                <span className="cell-sub">
                  ({t.dashboard.absenceSessions.replace("{n}", String(al.absent_sessions))})
                </span>
              </button>
            ))}
          </div>
        </section>
      )}

      <section className="kpi-grid">
        <div className="kpi-card">
          <div className="kpi-icon kpi-icon-blue" aria-hidden="true">
            <Users size={22} />
          </div>
          <div className="kpi-body">
            <span className="kpi-label">{t.dashboard.kpiActive}</span>
            <span className="kpi-value">{data.active_count}</span>
          </div>
        </div>

        <div className={`kpi-card ${data.overdue_count > 0 ? "kpi-danger" : ""}`}>
          <div
            className={`kpi-icon ${
              data.overdue_count > 0 ? "kpi-icon-red" : "kpi-icon-green"
            }`}
            aria-hidden="true"
          >
            <AlertCircle size={22} />
          </div>
          <div className="kpi-body">
            <span className="kpi-label">{t.dashboard.kpiOverdue}</span>
            <span className="kpi-value">{data.overdue_count}</span>
          </div>
        </div>

        <div className="kpi-card">
          <div className="kpi-icon kpi-icon-green" aria-hidden="true">
            <Wallet size={22} />
          </div>
          <div className="kpi-body">
            <span className="kpi-label">{t.dashboard.kpiCollected}</span>
            <span className="kpi-value">
              {formatMoney(data.collected_this_month_cents, t.currency)}
            </span>
          </div>
        </div>

        <div className={`kpi-card ${data.total_debt_cents > 0 ? "kpi-danger" : ""}`}>
          <div
            className={`kpi-icon ${
              data.total_debt_cents > 0 ? "kpi-icon-red" : "kpi-icon-green"
            }`}
            aria-hidden="true"
          >
            <Banknote size={22} />
          </div>
          <div className="kpi-body">
            <span className="kpi-label">{t.dashboard.kpiTotalDebt}</span>
            <span className="kpi-value">
              {formatMoney(data.total_debt_cents, t.currency)}
            </span>
          </div>
        </div>
      </section>

      <section className="card">
        <div className="section-header">
          <h2 className="section-title section-title-danger">
            <AlertCircle size={22} aria-hidden="true" />
            <span>{t.dashboard.overdueListTitle}</span>
            <span className="count-chip count-chip-danger">
              {data.overdue_list.length}
            </span>
          </h2>
        </div>

        {data.overdue_list.length === 0 ? (
          <div className="empty-state-inline">
            <CheckCircle2 size={22} className="text-success" aria-hidden="true" />
            <span>{t.dashboard.overdueEmpty}</span>
          </div>
        ) : (
          <div className="row-list">
            {data.overdue_list.map((item) => {
              const name = `${item.student.first_name} ${item.student.last_name}`;
              const lateText =
                item.summary.overdue_days === 0
                  ? t.dashboard.dueToday
                  : t.dashboard.daysLate.replace(
                      "{n}",
                      String(item.summary.overdue_days)
                    );
              return (
                <div key={item.student.id} className="due-row due-row-overdue">
                  <button
                    type="button"
                    className="due-row-main"
                    onClick={() => onOpenStudent(item.student.id)}
                  >
                    <div className="due-name">{name}</div>
                    <div className="due-meta">
                      <span>{t.grades[item.student.grade]}</span>
                      <span>•</span>
                      <span>
                        {t.dashboard.monthsCount.replace(
                          "{n}",
                          String(item.summary.overdue_months)
                        )}
                      </span>
                      <span>•</span>
                      <span className="text-danger font-semibold">{lateText}</span>
                    </div>
                  </button>

                  <div className="due-amount text-danger">
                    {formatMoney(item.summary.due_cents, t.currency)}
                  </div>

                  <div className="due-actions">
                    <button
                      type="button"
                      className="btn btn-primary"
                      onClick={() => onPayStudent(item)}
                    >
                      {t.common.pay}
                    </button>
                    {item.preferred_whatsapp && (
                      <button
                        type="button"
                        className="btn btn-whatsapp"
                        onClick={() => onWhatsAppReminder(item)}
                      >
                        <MessageCircle size={18} aria-hidden="true" />
                        <span>{t.common.whatsapp}</span>
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      <section className="card">
        <div className="section-header">
          <h2 className="section-title section-title-warning">
            <Clock size={22} aria-hidden="true" />
            <span>{t.dashboard.expiringListTitle}</span>
            <span className="count-chip count-chip-warning">
              {data.expiring_soon_list.length}
            </span>
          </h2>
        </div>

        {data.expiring_soon_list.length === 0 ? (
          <div className="empty-state-inline muted">
            <span>{t.dashboard.expiringEmpty}</span>
          </div>
        ) : (
          <div className="row-list">
            {data.expiring_soon_list.map((item) => {
              const name = `${item.student.first_name} ${item.student.last_name}`;
              const expText =
                item.summary.due_cents > 0
                  ? t.dashboard.inGrace
                  : item.summary.days_until_expiry === 0
                  ? t.dashboard.expiresToday
                  : t.dashboard.expiresInDays.replace(
                      "{n}",
                      String(item.summary.days_until_expiry ?? 0)
                    );
              return (
                <div key={item.student.id} className="due-row due-row-warning">
                  <button
                    type="button"
                    className="due-row-main"
                    onClick={() => onOpenStudent(item.student.id)}
                  >
                    <div className="due-name">{name}</div>
                    <div className="due-meta">
                      <span>{t.grades[item.student.grade]}</span>
                      <span>•</span>
                      <span className="text-warning font-semibold">{expText}</span>
                    </div>
                  </button>

                  <div className="due-amount">
                    {formatMoney(
                      item.summary.due_cents > 0
                        ? item.summary.due_cents
                        : item.student.monthly_fee_cents,
                      t.currency
                    )}
                  </div>

                  <div className="due-actions">
                    <button
                      type="button"
                      className="btn btn-primary"
                      onClick={() => onPayStudent(item)}
                    >
                      {t.common.pay}
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
