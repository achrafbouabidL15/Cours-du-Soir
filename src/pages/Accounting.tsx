import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  ChevronLeft,
  ChevronRight,
  Download,
  Plus,
  Trash2,
  TrendingDown,
  TrendingUp,
} from "lucide-react";
import { DatePicker } from "../components/DatePicker";
import { MOROCCAN_MONTHS, type Language, type Translations } from "../i18n";
import { api, isTauriRuntime } from "../lib/api";
import {
  formatIsoToDmy,
  formatMoney,
  parseMadInputToCents,
  todayIsoLocal,
} from "../lib/format";
import type { MonthlyAccounting } from "../lib/types";

interface AccountingProps {
  language: Language;
  t: Translations;
  onToast: (msg: string) => void;
  onError: (err: unknown) => void;
}

export function Accounting({ language, t, onToast, onError }: AccountingProps) {
  const inTauri = isTauriRuntime();
  const now = new Date();
  const [year, setYear] = useState(now.getFullYear());
  const [month, setMonth] = useState(now.getMonth() + 1);
  const [data, setData] = useState<MonthlyAccounting | null>(null);
  const [loading, setLoading] = useState(false);

  const [expDate, setExpDate] = useState(todayIsoLocal());
  const [expLabel, setExpLabel] = useState("");
  const [expAmount, setExpAmount] = useState("");
  const [expError, setExpError] = useState<string | null>(null);
  const [expBusy, setExpBusy] = useState(false);

  const loadMonth = useCallback(async () => {
    if (!inTauri) return;
    setLoading(true);
    try {
      const report = await api.getMonthlyAccounting(year, month);
      setData(report);
    } catch (err) {
      onError(err);
    } finally {
      setLoading(false);
    }
  }, [inTauri, year, month, onError]);

  useEffect(() => {
    loadMonth();
  }, [loadMonth]);

  function shiftMonth(delta: number) {
    let m = month + delta;
    let y = year;
    if (m < 1) {
      m = 12;
      y -= 1;
    } else if (m > 12) {
      m = 1;
      y += 1;
    }
    setYear(y);
    setMonth(m);
  }

  async function handleAddExpense(e: React.FormEvent) {
    e.preventDefault();
    if (!expLabel.trim()) {
      setExpError(t.errors.expense_label_required);
      return;
    }
    const cents = parseMadInputToCents(expAmount);
    if (cents === null || cents <= 0) {
      setExpError(t.errors.invalid_amount);
      return;
    }
    setExpError(null);
    setExpBusy(true);
    try {
      await api.addExpense(expDate, cents, expLabel.trim());
      setExpLabel("");
      setExpAmount("");
      await loadMonth();
      onToast(t.toasts.expenseAdded);
    } catch (err) {
      onError(err);
    } finally {
      setExpBusy(false);
    }
  }

  async function handleDeleteExpense(id: number) {
    try {
      await api.deleteExpense(id);
      await loadMonth();
      onToast(t.toasts.expenseDeleted);
    } catch (err) {
      onError(err);
    }
  }

  async function handleExportCsv() {
    try {
      const savedPath = await api.exportMonthCsv(year, month, language);
      if (savedPath) {
        onToast(t.accounting.csvExported);
      }
    } catch (err) {
      onError(err);
    }
  }

  const maxBar = Math.max(
    1,
    ...(data?.last_12_months.map((pt) => Math.max(pt.collected_cents, Math.abs(pt.net_cents))) ?? [1])
  );

  const PrevIcon = language === "ar" ? ChevronRight : ChevronLeft;
  const NextIcon = language === "ar" ? ChevronLeft : ChevronRight;

  return (
    <div className="stack-lg">
      <header className="page-header">
        <div className="header-with-back">
          <h1 className="page-title">{t.nav.accounting}</h1>
          <div className="month-switcher">
            <button
              type="button"
              className="icon-btn"
              onClick={() => shiftMonth(-1)}
              aria-label="prev"
            >
              <PrevIcon size={20} />
            </button>
            <strong className="month-switcher-label">
              {MOROCCAN_MONTHS[language][month - 1]} {year}
            </strong>
            <button
              type="button"
              className="icon-btn"
              onClick={() => shiftMonth(1)}
              aria-label="next"
            >
              <NextIcon size={20} />
            </button>
          </div>
        </div>

        <button
          type="button"
          className="btn btn-secondary"
          onClick={handleExportCsv}
        >
          <Download size={19} aria-hidden="true" />
          <span>{t.accounting.exportCsv}</span>
        </button>
      </header>

      {data?.is_current_month && (
        <div className="info-banner-soft">
          <AlertTriangle size={19} aria-hidden="true" />
          <span>{t.accounting.currentMonthNote}</span>
        </div>
      )}

      {!inTauri ? (
        <section className="card">
          <div className="empty-state">{t.errors.desktop_runtime_required}</div>
        </section>
      ) : loading && !data ? (
        <section className="card">
          <div className="empty-state">{t.common.loading}</div>
        </section>
      ) : data ? (
        <>
          <section className="kpi-grid">
            <div className="kpi-card">
              <div className="kpi-body">
                <span className="kpi-label">{t.accounting.due}</span>
                <span className="kpi-value">
                  {formatMoney(data.due_cents, t.currency)}
                </span>
                <span className="cell-sub">
                  {t.accounting.duePaid}: {formatMoney(data.due_paid_cents, t.currency)} •{" "}
                  {t.accounting.dueRemaining}:{" "}
                  <span className={data.due_remaining_cents > 0 ? "text-danger font-semibold" : ""}>
                    {formatMoney(data.due_remaining_cents, t.currency)}
                  </span>
                </span>
              </div>
            </div>

            <div className="kpi-card">
              <div className="kpi-body">
                <span className="kpi-label">{t.accounting.collected}</span>
                <span className="kpi-value">
                  {formatMoney(data.collected_cents, t.currency)}
                </span>
              </div>
            </div>

            <div className={`kpi-card ${data.losses_cents > 0 ? "kpi-danger" : ""}`}>
              <div className="kpi-body">
                <span className="kpi-label">{t.accounting.losses}</span>
                <span className={`kpi-value ${data.losses_cents > 0 ? "text-danger" : ""}`}>
                  {formatMoney(data.losses_cents, t.currency)}
                </span>
              </div>
            </div>

            <div className="kpi-card">
              <div className="kpi-body">
                <span className="kpi-label">{t.accounting.expenses}</span>
                <span className="kpi-value">
                  {formatMoney(data.expenses_cents, t.currency)}
                </span>
              </div>
            </div>
          </section>

          <section className="card net-card">
            <div>
              <div className="kpi-label">{t.accounting.net}</div>
              <div className={`net-value ${data.net_cents < 0 ? "text-danger" : "text-success"}`}>
                {formatMoney(data.net_cents, t.currency)}
              </div>
            </div>
            <div
              className={`compare-pill ${
                data.net_diff_cents > 0
                  ? "compare-up"
                  : data.net_diff_cents < 0
                  ? "compare-down"
                  : "compare-same"
              }`}
            >
              {data.net_diff_cents > 0 ? (
                <>
                  <TrendingUp size={19} aria-hidden="true" />
                  <span>
                    {t.accounting.compareIncrease.replace(
                      "{amount}",
                      formatMoney(data.net_diff_cents, t.currency)
                    )}
                  </span>
                </>
              ) : data.net_diff_cents < 0 ? (
                <>
                  <TrendingDown size={19} aria-hidden="true" />
                  <span>
                    {t.accounting.compareDecrease.replace(
                      "{amount}",
                      formatMoney(Math.abs(data.net_diff_cents), t.currency)
                    )}
                  </span>
                </>
              ) : (
                <span>{t.accounting.compareSame}</span>
              )}
            </div>
          </section>

          <section className="card stack-md">
            <h2 className="section-title">{t.accounting.chartTitle}</h2>
            <div className="chart-wrap">
              <svg
                viewBox="0 0 720 220"
                className="bar-chart"
                role="img"
                aria-label={t.accounting.chartTitle}
              >
                {data.last_12_months.map((pt, idx) => {
                  const xBase = idx * 60 + 10;
                  const colH = Math.max(2, Math.round((pt.collected_cents / maxBar) * 150));
                  const netH = Math.max(
                    2,
                    Math.round((Math.max(0, pt.net_cents) / maxBar) * 150)
                  );
                  const shortMonth =
                    language === "ar"
                      ? MOROCCAN_MONTHS.ar[pt.month - 1]
                      : MOROCCAN_MONTHS.fr[pt.month - 1].slice(0, 4);
                  return (
                    <g key={`${pt.year}-${pt.month}`}>
                      <rect
                        x={xBase}
                        y={170 - colH}
                        width={18}
                        height={colH}
                        rx={4}
                        fill="#93c5fd"
                      >
                        <title>
                          {MOROCCAN_MONTHS[language][pt.month - 1]} {pt.year}:{" "}
                          {formatMoney(pt.collected_cents, t.currency)}
                        </title>
                      </rect>
                      <rect
                        x={xBase + 20}
                        y={170 - netH}
                        width={18}
                        height={netH}
                        rx={4}
                        fill="#2563eb"
                      >
                        <title>
                          {t.accounting.net}: {formatMoney(pt.net_cents, t.currency)}
                        </title>
                      </rect>
                      <text
                        x={xBase + 19}
                        y={192}
                        textAnchor="middle"
                        fontSize="11"
                        fill="#516278"
                      >
                        {shortMonth}
                      </text>
                      <text
                        x={xBase + 19}
                        y={207}
                        textAnchor="middle"
                        fontSize="10"
                        fill="#7b8da3"
                      >
                        {pt.year}
                      </text>
                    </g>
                  );
                })}
                <line x1="0" y1="170" x2="720" y2="170" stroke="#d7e1ec" strokeWidth="1" />
              </svg>
            </div>
            <div className="chart-legend">
              <span>
                <span className="legend-dot" style={{ background: "#93c5fd" }} />
                {t.accounting.collected}
              </span>
              <span>
                <span className="legend-dot" style={{ background: "#2563eb" }} />
                {t.accounting.net}
              </span>
            </div>
          </section>

          <section className="card stack-md">
            <h2 className="section-title">{t.accounting.expensesTitle}</h2>

            <form className="form-grid" onSubmit={handleAddExpense}>
              <div className="field">
                <label htmlFor="exp-label">{t.accounting.expenseLabel}</label>
                <input
                  id="exp-label"
                  type="text"
                  className="input"
                  value={expLabel}
                  onChange={(e) => setExpLabel(e.target.value)}
                />
              </div>
              <div className="field">
                <label htmlFor="exp-amount">{t.accounting.expenseAmount}</label>
                <input
                  id="exp-amount"
                  type="text"
                  inputMode="decimal"
                  dir="ltr"
                  className="input"
                  value={expAmount}
                  onChange={(e) => setExpAmount(e.target.value)}
                />
              </div>
              <div className="field">
                <label htmlFor="exp-date">{t.accounting.expenseDate}</label>
                <DatePicker
                  id="exp-date"
                  value={expDate}
                  onChange={setExpDate}
                  language={language}
                  todayLabel={t.common.today}
                />
              </div>
              <div className="field" style={{ justifyContent: "flex-end" }}>
                <button type="submit" className="btn btn-primary" disabled={expBusy}>
                  <Plus size={18} aria-hidden="true" />
                  <span>{t.accounting.addExpense}</span>
                </button>
              </div>
            </form>

            {expError && <div className="error-box">{expError}</div>}

            {data.expenses.length === 0 ? (
              <div className="empty-state">{t.accounting.noExpenses}</div>
            ) : (
              <div className="table-scroll">
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>{t.accounting.expenseDate}</th>
                      <th>{t.accounting.expenseLabel}</th>
                      <th>{t.accounting.expenseAmount}</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {data.expenses.map((ex) => (
                      <tr key={ex.id}>
                        <td dir="ltr">{formatIsoToDmy(ex.date)}</td>
                        <td>{ex.label}</td>
                        <td className="font-semibold">
                          {formatMoney(ex.amount_cents, t.currency)}
                        </td>
                        <td className="cell-actions">
                          <button
                            type="button"
                            className="btn btn-danger-outline btn-sm"
                            onClick={() => handleDeleteExpense(ex.id)}
                          >
                            <Trash2 size={16} aria-hidden="true" />
                            <span>{t.common.delete}</span>
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </>
      ) : null}
    </div>
  );
}
