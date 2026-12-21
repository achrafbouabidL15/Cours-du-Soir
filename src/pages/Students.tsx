import { Plus, Search } from "lucide-react";
import { StatusBadge } from "../components/StatusBadge";
import type { Translations } from "../i18n";
import {
  formatIsoToDmy,
  formatMoney,
  GRADES_BY_CYCLE,
} from "../lib/format";
import type {
  Cycle,
  GroupDto,
  StudentFilter,
  StudentListItem,
} from "../lib/types";

interface StudentsProps {
  items: StudentListItem[];
  groups: GroupDto[];
  filter: StudentFilter;
  t: Translations;
  hasAnyStudents: boolean;
  onChangeFilter: (next: StudentFilter) => void;
  onNewStudent: () => void;
  onOpenStudent: (id: number) => void;
  onPayStudent: (item: StudentListItem) => void;
}

export function Students({
  items,
  groups,
  filter,
  t,
  hasAnyStudents,
  onChangeFilter,
  onNewStudent,
  onOpenStudent,
  onPayStudent,
}: StudentsProps) {
  const gradeOptions = filter.cycle
    ? GRADES_BY_CYCLE[filter.cycle as Cycle] ?? []
    : [...GRADES_BY_CYCLE.primary, ...GRADES_BY_CYCLE.middle, ...GRADES_BY_CYCLE.high];

  return (
    <div className="stack-lg">
      <header className="page-header">
        <h1 className="page-title">{t.nav.students}</h1>
        <button
          type="button"
          className="btn btn-primary btn-lg"
          onClick={onNewStudent}
        >
          <Plus size={22} aria-hidden="true" />
          <span>{t.common.newStudent.replace(/^\+\s*/, "")}</span>
        </button>
      </header>

      <section className="card stack-md">
        <div className="search-bar">
          <Search size={20} className="search-icon" aria-hidden="true" />
          <input
            type="search"
            className="search-input"
            placeholder={t.students.searchPlaceholder}
            value={filter.search ?? ""}
            onChange={(e) =>
              onChangeFilter({ ...filter, search: e.target.value })
            }
          />
        </div>

        <div className="filter-grid">
          <select
            className="select"
            aria-label={t.students.filterCycle}
            value={filter.cycle ?? ""}
            onChange={(e) =>
              onChangeFilter({
                ...filter,
                cycle: e.target.value || undefined,
                grade: undefined,
              })
            }
          >
            <option value="">
              {t.students.filterCycle}: {t.common.all}
            </option>
            <option value="primary">{t.cycles.primary}</option>
            <option value="middle">{t.cycles.middle}</option>
            <option value="high">{t.cycles.high}</option>
          </select>

          <select
            className="select"
            aria-label={t.students.filterGrade}
            value={filter.grade ?? ""}
            onChange={(e) =>
              onChangeFilter({
                ...filter,
                grade: e.target.value || undefined,
              })
            }
          >
            <option value="">
              {t.students.filterGrade}: {t.common.all}
            </option>
            {gradeOptions.map((g) => (
              <option key={g} value={g}>
                {t.grades[g]}
              </option>
            ))}
          </select>

          <select
            className="select"
            aria-label={t.students.filterGroup}
            value={filter.group_id ?? ""}
            onChange={(e) =>
              onChangeFilter({
                ...filter,
                group_id: e.target.value ? Number(e.target.value) : null,
              })
            }
          >
            <option value="">
              {t.students.filterGroup}: {t.common.all}
            </option>
            {groups.map((g) => (
              <option key={g.id} value={g.id}>
                {g.name}
              </option>
            ))}
          </select>

          <select
            className="select"
            aria-label={t.students.filterStatus}
            value={filter.payment_status ?? ""}
            onChange={(e) =>
              onChangeFilter({
                ...filter,
                payment_status: e.target.value || undefined,
              })
            }
          >
            <option value="">
              {t.students.filterStatus}: {t.common.all}
            </option>
            <option value="overdue">{t.status.overdue}</option>
            <option value="expiring_soon">{t.status.expiring_soon}</option>
            <option value="paid">{t.status.paid}</option>
            <option value="paused">{t.status.paused}</option>
            <option value="exempt">{t.status.exempt}</option>
          </select>
        </div>
      </section>

      <section className="card table-card">
        {items.length === 0 ? (
          <div className="empty-state">
            {hasAnyStudents ? t.students.emptySearch : t.students.emptyList}
          </div>
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>{t.students.colName}</th>
                  <th>{t.students.colGrade}</th>
                  <th>{t.students.colStatus}</th>
                  <th>{t.students.colFee}</th>
                  <th>{t.students.colBalance}</th>
                  <th aria-label={t.common.pay} />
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
                        {item.preferred_whatsapp && (
                          <div className="cell-sub" dir="ltr">
                            {item.preferred_whatsapp}
                          </div>
                        )}
                      </td>
                      <td>
                        <div>{t.grades[s.grade]}</div>
                        {s.group_name && (
                          <div className="cell-sub">{s.group_name}</div>
                        )}
                      </td>
                      <td>
                        <StatusBadge status={sum.payment_status} t={t} />
                      </td>
                      <td>
                        {s.is_exempt
                          ? t.status.exempt
                          : formatMoney(s.monthly_fee_cents, t.currency)}
                      </td>
                      <td>
                        {sum.due_cents > 0 ? (
                          <span className="text-danger font-semibold">
                            {t.students.owedAmount.replace(
                              "{amount}",
                              formatMoney(sum.due_cents, t.currency)
                            )}
                          </span>
                        ) : sum.paid_until ? (
                          <span>
                            {t.students.paidUntil.replace(
                              "{date}",
                              formatIsoToDmy(sum.paid_until)
                            )}
                          </span>
                        ) : sum.credit_cents > 0 ? (
                          <span>
                            {t.students.creditBalance.replace(
                              "{amount}",
                              formatMoney(sum.credit_cents, t.currency)
                            )}
                          </span>
                        ) : (
                          <span>—</span>
                        )}
                      </td>
                      <td className="cell-actions">
                        {!s.is_exempt && (
                          <button
                            type="button"
                            className="btn btn-primary btn-sm"
                            onClick={() => onPayStudent(item)}
                          >
                            {t.common.pay}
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
    </div>
  );
}
