import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  CreateStudentInput,
  DashboardData,
  DuplicateWarning,
  GroupDto,
  RecordPaymentInput,
  RecordPaymentResult,
  StudentDetail,
  StudentFilter,
  StudentInput,
  StudentListItem,
} from "./types";

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export const api = {
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  getSettings: () => invoke<AppSettings>("cmd_get_settings"),
  setLanguage: (language: "ar" | "fr") =>
    invoke<AppSettings>("cmd_set_language", { language }),
  setDefaultFees: (
    primaryCents: number,
    middleCents: number,
    highCents: number
  ) =>
    invoke<AppSettings>("cmd_set_default_fees", {
      primaryCents,
      middleCents,
      highCents,
    }),
  completeOnboarding: () => invoke<AppSettings>("cmd_complete_onboarding"),
  listGroups: () => invoke<GroupDto[]>("cmd_list_groups"),
  confirmClock: () => invoke<DashboardData>("cmd_confirm_clock"),
  getDashboard: () => invoke<DashboardData>("cmd_get_dashboard"),
  listStudents: (filter: StudentFilter) =>
    invoke<StudentListItem[]>("cmd_list_students", { filter }),
  getStudentDetail: (studentId: number) =>
    invoke<StudentDetail>("cmd_get_student_detail", { studentId }),
  checkDuplicates: (payload: {
    firstName: string;
    lastName: string;
    studentPhone: string;
    guardianPhone: string;
    whatsapp: string;
    excludeId: number | null;
  }) => invoke<DuplicateWarning[]>("cmd_check_duplicates", payload),
  createStudent: (input: CreateStudentInput) =>
    invoke<StudentDetail>("cmd_create_student", { input }),
  updateStudent: (studentId: number, data: StudentInput) =>
    invoke<StudentDetail>("cmd_update_student", { studentId, data }),
  recordPayment: (input: RecordPaymentInput) =>
    invoke<RecordPaymentResult>("cmd_record_payment", { input }),
  voidPayment: (paymentId: number, reason: string) =>
    invoke<StudentDetail>("cmd_void_payment", { paymentId, reason }),
  unvoidPayment: (paymentId: number) =>
    invoke<StudentDetail>("cmd_unvoid_payment", { paymentId }),
  openWhatsApp: (
    studentId: number,
    kind: "reminder" | "receipt",
    amountCents?: number
  ) =>
    invoke<string>("cmd_open_whatsapp", {
      studentId,
      kind,
      amountCents: amountCents ?? null,
    }),
};
