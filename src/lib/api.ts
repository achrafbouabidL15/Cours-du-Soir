import { invoke } from "@tauri-apps/api/core";
import type {
  AbsenceAlert,
  AppSettings,
  AttendanceSheetRow,
  CreateStudentInput,
  DashboardData,
  DuplicateWarning,
  GroupDto,
  LeaveDebtChoice,
  MonthlyAccounting,
  PausePaidChoice,
  PauseUnpaidChoice,
  RecordPaymentInput,
  RecordPaymentResult,
  StudentDetail,
  StudentFilter,
  StudentInput,
  StudentListItem,
  UpdateSettingsInput,
} from "./types";

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    return Promise.reject(new Error("desktop_runtime_required"));
  }
  return invoke<T>(cmd, args);
}

export const api = {
  getAppInfo: () => call<AppInfo>("get_app_info"),
  getSettings: () => call<AppSettings>("cmd_get_settings"),
  setLanguage: (language: "ar" | "fr") =>
    call<AppSettings>("cmd_set_language", { language }),
  setDefaultFees: (
    primaryCents: number,
    middleCents: number,
    highCents: number
  ) =>
    call<AppSettings>("cmd_set_default_fees", {
      primaryCents,
      middleCents,
      highCents,
    }),
  updateSettings: (input: UpdateSettingsInput) =>
    call<AppSettings>("cmd_update_settings", { input }),
  completeOnboarding: () => call<AppSettings>("cmd_complete_onboarding"),

  listGroups: () => call<GroupDto[]>("cmd_list_groups"),
  createGroup: (name: string, days: string, time: string) =>
    call<GroupDto[]>("cmd_create_group", { name, days, time }),
  updateGroup: (id: number, name: string, days: string, time: string) =>
    call<GroupDto[]>("cmd_update_group", { id, name, days, time }),
  archiveGroup: (id: number) => call<GroupDto[]>("cmd_archive_group", { id }),

  confirmClock: () => call<DashboardData>("cmd_confirm_clock"),
  getDashboard: () => call<DashboardData>("cmd_get_dashboard"),
  listStudents: (filter: StudentFilter) =>
    call<StudentListItem[]>("cmd_list_students", { filter }),
  getStudentDetail: (studentId: number) =>
    call<StudentDetail>("cmd_get_student_detail", { studentId }),
  checkDuplicates: (payload: {
    firstName: string;
    lastName: string;
    studentPhone: string;
    guardianPhone: string;
    whatsapp: string;
    excludeId: number | null;
  }) => call<DuplicateWarning[]>("cmd_check_duplicates", payload),
  createStudent: (input: CreateStudentInput) =>
    call<StudentDetail>("cmd_create_student", { input }),
  updateStudent: (studentId: number, data: StudentInput) =>
    call<StudentDetail>("cmd_update_student", { studentId, data }),

  recordPayment: (input: RecordPaymentInput) =>
    call<RecordPaymentResult>("cmd_record_payment", { input }),
  voidPayment: (paymentId: number, reason: string) =>
    call<StudentDetail>("cmd_void_payment", { paymentId, reason }),
  unvoidPayment: (paymentId: number) =>
    call<StudentDetail>("cmd_unvoid_payment", { paymentId }),

  pauseStudent: (payload: {
    studentId: number;
    pauseDate: string;
    unpaidChoice: PauseUnpaidChoice;
    paidChoice: PausePaidChoice;
    note: string;
  }) => call<StudentDetail>("cmd_pause_student", payload),
  resumeStudent: (studentId: number, resumeDate: string, note: string) =>
    call<StudentDetail>("cmd_resume_student", { studentId, resumeDate, note }),
  leaveStudent: (payload: {
    studentId: number;
    leftDate: string;
    reason: string;
    debtChoice: LeaveDebtChoice;
  }) => call<StudentDetail>("cmd_leave_student", payload),
  restoreStudent: (studentId: number, restoreDate: string, note: string) =>
    call<StudentDetail>("cmd_restore_student", {
      studentId,
      restoreDate,
      note,
    }),
  holidayPause: (payload: {
    pauseDate: string;
    unpaidChoice: PauseUnpaidChoice;
    paidChoice: PausePaidChoice;
    note: string;
    studentIds: number[] | null;
  }) => call<number>("cmd_holiday_pause", payload),
  holidayResume: (resumeDate: string, studentIds: number[], note: string) =>
    call<number>("cmd_holiday_resume", { resumeDate, studentIds, note }),

  getAttendanceSheet: (groupId: number | null, date: string) =>
    call<AttendanceSheetRow[]>("cmd_get_attendance_sheet", { groupId, date }),
  setAttendanceMark: (studentId: number, date: string, present: boolean) =>
    call<void>("cmd_set_attendance_mark", { studentId, date, present }),
  getAbsenceAlerts: () => call<AbsenceAlert[]>("cmd_get_absence_alerts"),

  getMonthlyAccounting: (year: number, month: number) =>
    call<MonthlyAccounting>("cmd_get_monthly_accounting", { year, month }),
  addExpense: (date: string, amountCents: number, label: string) =>
    call<number>("cmd_add_expense", { date, amountCents, label }),
  deleteExpense: (expenseId: number) =>
    call<void>("cmd_delete_expense", { expenseId }),
  exportMonthCsv: (year: number, month: number, lang: "ar" | "fr") =>
    call<string | null>("cmd_export_month_csv", { year, month, lang }),

  exportBackup: () => call<string | null>("cmd_export_backup"),
  restoreBackup: () => call<string | null>("cmd_restore_backup"),

  isPinEnabled: () => call<boolean>("cmd_is_pin_enabled"),
  enablePin: (pin: string) => call<string>("cmd_enable_pin", { pin }),
  verifyPin: (pin: string) => call<boolean>("cmd_verify_pin", { pin }),
  disablePin: (currentPin: string) =>
    call<void>("cmd_disable_pin", { currentPin }),
  recoverPin: (recoveryCode: string) =>
    call<void>("cmd_recover_pin", { recoveryCode }),

  openWhatsApp: (
    studentId: number,
    kind: "reminder" | "receipt",
    amountCents?: number
  ) =>
    call<string>("cmd_open_whatsapp", {
      studentId,
      kind,
      amountCents: amountCents ?? null,
    }),
};
