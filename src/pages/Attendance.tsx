import { useCallback, useEffect, useState } from "react";
import { AlertCircle, AlertTriangle, Check, X } from "lucide-react";
import { DatePicker } from "../components/DatePicker";
import type { Language, Translations } from "../i18n";
import { api, isTauriRuntime } from "../lib/api";
import { formatMoney, todayIsoLocal } from "../lib/format";
import type { AbsenceAlert, AttendanceSheetRow } from "../lib/types";

interface AttendanceProps {
  language: Language;
  t: Translations;
  onOpenStudent: (id: number) => void;
  onError: (err: unknown) => void;
}

export function Attendance({
  language,
  t,
  onOpenStudent,
  onError,
}: AttendanceProps) {
  const inTauri = isTauriRuntime();
  const [date, setDate] = useState(todayIsoLocal());
  const [rows, setRows] = useState<AttendanceSheetRow[]>([]);
  const [alerts, setAlerts] = useState<AbsenceAlert[]>([]);
  const [loading, setLoading] = useState(false);

  const loadSheet = useCallback(async () => {
    if (!inTauri) return;
    setLoading(true);
    try {
      const [sheet, absAlerts] = await Promise.all([
        api.getAttendanceSheet(date),
        api.getAbsenceAlerts(),
      ]);
      setRows(sheet);
      setAlerts(absAlerts);
    } catch (err) {
      onError(err);
    } finally {
      setLoading(false);
    }
  }, [inTauri, date, onError]);

  useEffect(() => {
    loadSheet();
  }, [loadSheet]);

  async function handleToggle(row: AttendanceSheetRow) {
    const nextPresent = row.present === true ? false : true;
    try {
      await api.setAttendanceMark(row.student_id, date, nextPresent);
      await loadSheet();
    } catch (err) {
      onError(err);
    }
  }

  return (
    <div className="stack-lg">
      <header className="page-header">
        <h1 className="page-title">{t.nav.attendance}</h1>
      </header>

      {alerts.length > 0 && (
        <section className="warning-box stack-sm" role="alert">
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <AlertTriangle size={22} aria-hidden="true" />
            <strong>{t.attendance.alertBanner}</strong>
          </div>
          <div className="alert-chips">
            {alerts.map((al) => (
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

      <section className="card stack-md">
        <div className="field" style={{ maxWidth: 320 }}>
          <label htmlFor="att-date">{t.attendance.dateLabel}</label>
          <DatePicker
            id="att-date"
            value={date}
            onChange={setDate}
            language={language}
            todayLabel={t.common.today}
          />
        </div>

        <p className="muted-paragraph">{t.attendance.hint}</p>
      </section>

      <section className="card">
        {loading && rows.length === 0 ? (
          <div className="empty-state">{t.common.loading}</div>
        ) : rows.length === 0 ? (
          <div className="empty-state">{t.attendance.empty}</div>
        ) : (
          <div className="row-list">
            {rows.map((row) => {
              const isOverdue = row.payment_status === "overdue";
              const stateClass =
                row.present === true
                  ? "att-present"
                  : row.present === false
                  ? "att-absent"
                  : "att-unmarked";
              return (
                <button
                  key={row.student_id}
                  type="button"
                  className={`att-row ${stateClass}`}
                  onClick={() => handleToggle(row)}
                >
                  <div className="att-student">
                    <span className="due-name">{row.full_name}</span>
                    <span className="meta-chip">{t.grades[row.grade]}</span>
                    {isOverdue && (
                      <span className="badge badge-overdue">
                        <AlertCircle size={15} aria-hidden="true" />
                        <span>
                          {t.attendance.unpaidMark} (
                          {formatMoney(row.due_cents, t.currency)})
                        </span>
                      </span>
                    )}
                  </div>

                  <div className={`att-status-pill ${stateClass}`}>
                    {row.present === true ? (
                      <>
                        <Check size={18} aria-hidden="true" />
                        <span>{t.attendance.present}</span>
                      </>
                    ) : row.present === false ? (
                      <>
                        <X size={18} aria-hidden="true" />
                        <span>{t.attendance.absent}</span>
                      </>
                    ) : (
                      <span>{t.attendance.unmarked}</span>
                    )}
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
