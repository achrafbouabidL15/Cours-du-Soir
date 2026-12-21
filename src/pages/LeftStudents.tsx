import { useState } from "react";
import { RotateCcw } from "lucide-react";
import { SimpleDateModal } from "../components/LifecycleModals";
import type { Language, Translations } from "../i18n";
import { formatIsoToDmy, formatMoney } from "../lib/format";
import type { StudentListItem } from "../lib/types";

interface LeftStudentsProps {
  items: StudentListItem[];
  language: Language;
  t: Translations;
  onOpenStudent: (id: number) => void;
  onRestore: (studentId: number, restoreDate: string, note: string) => Promise<void>;
}

export function LeftStudents({
  items,
  language,
  t,
  onOpenStudent,
  onRestore,
}: LeftStudentsProps) {
  const [restoreTarget, setRestoreTarget] = useState<StudentListItem | null>(null);

  return (
    <div className="stack-lg">
      <header className="page-header">
        <h1 className="page-title">{t.nav.left}</h1>
      </header>

      <section className="card table-card">
        {items.length === 0 ? (
          <div className="empty-state">{t.left.empty}</div>
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>{t.students.colName}</th>
                  <th>{t.students.colGrade}</th>
                  <th>{t.left.colJoined}</th>
                  <th>{t.left.colLeftOn}</th>
                  <th>{t.left.colTotalPaid}</th>
                  <th>{t.left.colDebt}</th>
                  <th>{t.left.colReason}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {items.map((item) => {
                  const s = item.student;
                  const sum = item.summary;
                  return (
                    <tr key={s.id}>
                      <td>
                        <button
                          type="button"
                          className="table-link"
                          onClick={() => onOpenStudent(s.id)}
                        >
                          {s.first_name} {s.last_name}
                        </button>
                      </td>
                      <td>{t.grades[s.grade]}</td>
                      <td dir="ltr">{formatIsoToDmy(s.joined_on)}</td>
                      <td dir="ltr">{formatIsoToDmy(s.left_on)}</td>
                      <td>{formatMoney(sum.total_paid_cents, t.currency)}</td>
                      <td className={sum.due_cents > 0 ? "text-danger font-semibold" : ""}>
                        {formatMoney(sum.due_cents, t.currency)}
                      </td>
                      <td>{s.leave_reason || "—"}</td>
                      <td className="cell-actions">
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          onClick={() => setRestoreTarget(item)}
                        >
                          <RotateCcw size={16} aria-hidden="true" />
                          <span>{t.detail.restoreAction}</span>
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {restoreTarget && (
        <SimpleDateModal
          title={`${t.lifecycle.restoreTitle} — ${restoreTarget.student.first_name} ${restoreTarget.student.last_name}`}
          dateLabel={t.lifecycle.restoreDate}
          hint={t.lifecycle.restoreHint}
          language={language}
          t={t}
          onClose={() => setRestoreTarget(null)}
          onConfirm={async (date, note) => {
            await onRestore(restoreTarget.student.id, date, note);
            setRestoreTarget(null);
          }}
        />
      )}
    </div>
  );
}
