import { useCallback, useEffect, useRef, useState } from "react";
import { ClockGuardModal } from "./components/ClockGuardModal";
import { Layout, type NavPage } from "./components/Layout";
import { PaymentModal } from "./components/PaymentModal";
import { Toast, type ToastMessage } from "./components/Toast";
import {
  applyDocumentDirection,
  dictionaries,
  type Language,
  type Translations,
} from "./i18n";
import { api, isTauriRuntime } from "./lib/api";
import { formatMoney, todayIsoLocal } from "./lib/format";
import type {
  AppSettings,
  CreateStudentInput,
  DashboardData,
  GroupDto,
  RecordPaymentResult,
  StudentDetail as StudentDetailData,
  StudentFilter,
  StudentInput,
  StudentListItem,
} from "./lib/types";
import { Dashboard } from "./pages/Dashboard";
import { Onboarding } from "./pages/Onboarding";
import { StudentDetail } from "./pages/StudentDetail";
import { StudentForm } from "./pages/StudentForm";
import { Students } from "./pages/Students";

type SubView =
  | { kind: "none" }
  | { kind: "create_student" }
  | { kind: "edit_student"; detail: StudentDetailData }
  | { kind: "student_detail"; detail: StudentDetailData };

const FALLBACK_SETTINGS: AppSettings = {
  language: "ar",
  fee_primary_cents: 15000,
  fee_middle_cents: 20000,
  fee_high_cents: 25000,
  grace_days: 0,
  warn_days: 3,
  wa_reminder_ar: "",
  wa_reminder_fr: "",
  wa_receipt_ar: "",
  wa_receipt_fr: "",
  onboarding_completed: true,
  last_seen_date: null,
};

function mapError(err: unknown, t: Translations): string {
  const raw = err instanceof Error ? err.message : String(err);
  const key = raw.includes(":") ? raw.split(":").slice(1).join(":").trim() : raw;
  const known = t.errors as Record<string, string>;
  return known[key] ?? t.errors.generic;
}

export function App() {
  const inTauri = isTauriRuntime();
  const [settings, setSettings] = useState<AppSettings>(FALLBACK_SETTINGS);
  const [language, setLanguage] = useState<Language>("ar");
  const [version, setVersion] = useState("0.1.0");
  const [activePage, setActivePage] = useState<NavPage>("dashboard");
  const [subView, setSubView] = useState<SubView>({ kind: "none" });
  const [loading, setLoading] = useState(true);

  const [dashboard, setDashboard] = useState<DashboardData>({
    today: todayIsoLocal(),
    clock_check: { kind: "ok" },
    active_count: 0,
    overdue_count: 0,
    collected_this_month_cents: 0,
    total_debt_cents: 0,
    overdue_list: [],
    expiring_soon_list: [],
  });
  const [groups, setGroups] = useState<GroupDto[]>([]);
  const [students, setStudents] = useState<StudentListItem[]>([]);
  const [hasAnyStudents, setHasAnyStudents] = useState(false);
  const [filter, setFilter] = useState<StudentFilter>({ include_left: false });

  const [paymentTarget, setPaymentTarget] = useState<StudentListItem | null>(null);
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const toastSeq = useRef(1);
  const lastDayRef = useRef(todayIsoLocal());

  const t = dictionaries[language];

  useEffect(() => {
    applyDocumentDirection(language);
  }, [language]);

  const showToast = useCallback((text: string, onUndo?: () => void) => {
    toastSeq.current += 1;
    setToast({ id: toastSeq.current, text, onUndo });
  }, []);

  const refreshData = useCallback(
    async (activeFilter: StudentFilter) => {
      if (!inTauri) return;
      const [dash, list, allUnfiltered, grps] = await Promise.all([
        api.getDashboard(),
        api.listStudents({ ...activeFilter, include_left: false }),
        api.listStudents({ include_left: false }),
        api.listGroups(),
      ]);
      setDashboard(dash);
      setStudents(list);
      setHasAnyStudents(allUnfiltered.length > 0);
      setGroups(grps);
    },
    [inTauri]
  );

  // Initial load
  useEffect(() => {
    let alive = true;
    async function boot() {
      if (!inTauri) {
        if (alive) setLoading(false);
        return;
      }
      try {
        const [info, st] = await Promise.all([
          api.getAppInfo(),
          api.getSettings(),
        ]);
        if (!alive) return;
        setVersion(info.version);
        setSettings(st);
        setLanguage(st.language);
        await refreshData({ include_left: false });
      } finally {
        if (alive) setLoading(false);
      }
    }
    boot();
    return () => {
      alive = false;
    };
  }, [inTauri, refreshData]);

  // Day-rollover check while app remains open
  useEffect(() => {
    if (!inTauri) return;
    const timer = window.setInterval(() => {
      const current = todayIsoLocal();
      if (current !== lastDayRef.current) {
        lastDayRef.current = current;
        refreshData(filter).catch(() => {});
      }
    }, 60_000);
    return () => window.clearInterval(timer);
  }, [inTauri, filter, refreshData]);

  // Instant student search / filter
  useEffect(() => {
    if (!inTauri || loading) return;
    const timer = window.setTimeout(() => {
      api
        .listStudents({ ...filter, include_left: false })
        .then(setStudents)
        .catch(() => {});
    }, 120);
    return () => window.clearTimeout(timer);
  }, [filter, inTauri, loading]);

  async function handleOpenStudent(studentId: number) {
    try {
      const detail = await api.getStudentDetail(studentId);
      setSubView({ kind: "student_detail", detail });
    } catch (err) {
      showToast(mapError(err, t));
    }
  }

  async function handleCreateStudent(input: CreateStudentInput) {
    const detail = await api.createStudent(input);
    await refreshData(filter);
    setSubView({ kind: "student_detail", detail });
    showToast(t.toasts.studentCreated);
  }

  async function handleUpdateStudent(studentId: number, data: StudentInput) {
    const previous =
      subView.kind === "edit_student" ? subView.detail.student : null;
    const detail = await api.updateStudent(studentId, data);
    await refreshData(filter);
    setSubView({ kind: "student_detail", detail });

    if (previous) {
      const prevPayload: StudentInput = {
        first_name: previous.first_name,
        last_name: previous.last_name,
        grade: previous.grade,
        group_id: previous.group_id,
        student_phone: previous.student_phone,
        guardian_name: previous.guardian_name,
        guardian_phone: previous.guardian_phone,
        whatsapp: previous.whatsapp,
        monthly_fee_cents: previous.monthly_fee_cents,
        is_exempt: previous.is_exempt,
        joined_on: previous.joined_on,
        billing_anchor: previous.billing_anchor,
        notes: previous.notes,
      };
      showToast(t.toasts.studentUpdated, async () => {
        const restored = await api.updateStudent(studentId, prevPayload);
        await refreshData(filter);
        setSubView((cur) =>
          cur.kind === "student_detail" && cur.detail.student.id === studentId
            ? { kind: "student_detail", detail: restored }
            : cur
        );
        showToast(t.toasts.undone);
      });
    } else {
      showToast(t.toasts.studentUpdated);
    }
  }

  async function handlePaymentRecorded(
    result: RecordPaymentResult,
    paidCents: number
  ) {
    await refreshData(filter);
    setSubView((cur) =>
      cur.kind === "student_detail" &&
      cur.detail.student.id === result.detail.student.id
        ? { kind: "student_detail", detail: result.detail }
        : cur
    );
    showToast(
      t.toasts.paymentRecorded.replace(
        "{amount}",
        formatMoney(paidCents, t.currency)
      ),
      async () => {
        const afterUndo = await api.voidPayment(
          result.payment_id,
          t.common.undo
        );
        await refreshData(filter);
        setSubView((cur) =>
          cur.kind === "student_detail" &&
          cur.detail.student.id === afterUndo.student.id
            ? { kind: "student_detail", detail: afterUndo }
            : cur
        );
        showToast(t.toasts.undone);
      }
    );
  }

  async function handleVoidPayment(paymentId: number, reason: string) {
    const detail = await api.voidPayment(paymentId, reason);
    await refreshData(filter);
    setSubView({ kind: "student_detail", detail });
    showToast(t.toasts.paymentVoided, async () => {
      const restored = await api.unvoidPayment(paymentId);
      await refreshData(filter);
      setSubView({ kind: "student_detail", detail: restored });
      showToast(t.toasts.undone);
    });
  }

  async function handleWhatsAppReminder(item: StudentListItem) {
    try {
      await api.openWhatsApp(
        item.student.id,
        "reminder",
        item.summary.due_cents
      );
      showToast(t.toasts.whatsappOpened);
    } catch (err) {
      showToast(mapError(err, t));
    }
  }

  async function handleConfirmClock() {
    try {
      const dash = await api.confirmClock();
      setDashboard(dash);
      await refreshData(filter);
    } catch (err) {
      showToast(mapError(err, t));
    }
  }

  if (loading) {
    return <div className="loading-screen">{t.common.loading}</div>;
  }

  if (inTauri && !settings.onboarding_completed) {
    return (
      <Onboarding
        settings={settings}
        language={language}
        t={t}
        onSelectLanguage={async (lang) => {
          setLanguage(lang);
          const updated = await api.setLanguage(lang);
          setSettings(updated);
        }}
        onSaveFees={async (primary, middle, high) => {
          const updated = await api.setDefaultFees(primary, middle, high);
          setSettings(updated);
        }}
        onFinish={async (addFirstStudent) => {
          const updated = await api.completeOnboarding();
          setSettings(updated);
          await refreshData(filter);
          if (addFirstStudent) {
            setActivePage("students");
            setSubView({ kind: "create_student" });
          }
        }}
      />
    );
  }

  let content = null;
  if (subView.kind === "create_student") {
    content = (
      <StudentForm
        mode="create"
        settings={settings}
        groups={groups}
        language={language}
        t={t}
        onCancel={() => setSubView({ kind: "none" })}
        onCreate={handleCreateStudent}
        onUpdate={handleUpdateStudent}
      />
    );
  } else if (subView.kind === "edit_student") {
    content = (
      <StudentForm
        mode="edit"
        initial={subView.detail.student}
        settings={settings}
        groups={groups}
        language={language}
        t={t}
        onCancel={() =>
          setSubView({ kind: "student_detail", detail: subView.detail })
        }
        onCreate={handleCreateStudent}
        onUpdate={handleUpdateStudent}
      />
    );
  } else if (subView.kind === "student_detail") {
    content = (
      <StudentDetail
        detail={subView.detail}
        language={language}
        t={t}
        onBack={() => setSubView({ kind: "none" })}
        onEdit={() =>
          setSubView({ kind: "edit_student", detail: subView.detail })
        }
        onPay={(item) => setPaymentTarget(item)}
        onWhatsApp={() =>
          handleWhatsAppReminder({
            student: subView.detail.student,
            summary: subView.detail.summary,
            preferred_whatsapp: subView.detail.preferred_whatsapp,
          })
        }
        onVoidPayment={handleVoidPayment}
      />
    );
  } else if (activePage === "dashboard") {
    content = (
      <Dashboard
        data={dashboard}
        t={t}
        onNewStudent={() => {
          setActivePage("students");
          setSubView({ kind: "create_student" });
        }}
        onOpenStudent={handleOpenStudent}
        onPayStudent={(item) => setPaymentTarget(item)}
        onWhatsAppReminder={handleWhatsAppReminder}
      />
    );
  } else if (activePage === "students") {
    content = (
      <Students
        items={students}
        groups={groups}
        filter={filter}
        t={t}
        hasAnyStudents={hasAnyStudents}
        onChangeFilter={setFilter}
        onNewStudent={() => setSubView({ kind: "create_student" })}
        onOpenStudent={handleOpenStudent}
        onPayStudent={(item) => setPaymentTarget(item)}
      />
    );
  } else {
    content = (
      <div className="stack-lg">
        <header className="page-header">
          <h1 className="page-title">{t.nav[activePage]}</h1>
        </header>
        <section className="card">
          <p className="muted-paragraph" style={{ margin: 0 }}>
            {t.common.sectionComingSoon}
          </p>
        </section>
      </div>
    );
  }

  return (
    <Layout
      t={t}
      activePage={activePage}
      onNavigate={(page) => {
        setActivePage(page);
        setSubView({ kind: "none" });
      }}
      footerInfo={`${t.meta.version} ${version}`}
    >
      {!inTauri && (
        <div className="browser-banner" role="note">
          {t.common.browserNotice}
        </div>
      )}

      {content}

      {paymentTarget && (
        <PaymentModal
          item={paymentTarget}
          language={language}
          t={t}
          onClose={() => setPaymentTarget(null)}
          onRecorded={handlePaymentRecorded}
          onError={(err) => showToast(mapError(err, t))}
          onWhatsAppOpened={() => showToast(t.toasts.whatsappOpened)}
        />
      )}

      {inTauri && dashboard.clock_check.kind !== "ok" && (
        <ClockGuardModal
          check={dashboard.clock_check}
          t={t}
          onConfirm={handleConfirmClock}
        />
      )}

      <Toast
        toast={toast}
        undoLabel={t.common.undo}
        closeLabel={t.common.close}
        onDismiss={() => setToast(null)}
      />
    </Layout>
  );
}

export default App;
