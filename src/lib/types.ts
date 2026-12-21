export type Cycle = "primary" | "middle" | "high";

export type Grade =
  | "1"
  | "2"
  | "3"
  | "4"
  | "5"
  | "6"
  | "m1"
  | "m2"
  | "m3"
  | "tc"
  | "1bac"
  | "2bac";

export type StudentLifecycle = "active" | "paused" | "left";

export type PaymentStatus =
  | "overdue"
  | "expiring_soon"
  | "paid"
  | "paused"
  | "exempt"
  | "left";

export type ChargeState = "open" | "cancelled" | "written_off";

export type PauseUnpaidChoice = "keep_as_debt" | "cancel";
export type PausePaidChoice = "keep_counted" | "convert_to_credit";
export type LeaveDebtChoice = "wait_for_it" | "write_off" | "cancel";

export type ClockCheck =
  | { kind: "ok" }
  | { kind: "rollback"; last_seen: string; today: string }
  | { kind: "large_jump"; last_seen: string; today: string; days_jumped: number };

export interface AppSettings {
  language: "ar" | "fr";
  fee_primary_cents: number;
  fee_middle_cents: number;
  fee_high_cents: number;
  grace_days: number;
  warn_days: number;
  wa_reminder_ar: string;
  wa_reminder_fr: string;
  wa_receipt_ar: string;
  wa_receipt_fr: string;
  onboarding_completed: boolean;
  last_seen_date: string | null;
  pin_enabled: boolean;
  last_external_backup_on: string | null;
  backup_reminder_days: number | null;
  active_holiday_started_on: string | null;
}

export interface UpdateSettingsInput {
  language: "ar" | "fr";
  fee_primary_cents: number;
  fee_middle_cents: number;
  fee_high_cents: number;
  grace_days: number;
  warn_days: number;
  wa_reminder_ar: string;
  wa_reminder_fr: string;
  wa_receipt_ar: string;
  wa_receipt_fr: string;
}

export interface GroupDto {
  id: number;
  name: string;
  days: string;
  time: string;
  is_active: boolean;
}

export interface StudentRow {
  id: number;
  first_name: string;
  last_name: string;
  cycle: Cycle;
  grade: Grade;
  group_id: number | null;
  group_name: string | null;
  student_phone: string;
  guardian_name: string;
  guardian_phone: string;
  whatsapp: string;
  monthly_fee_cents: number;
  is_exempt: boolean;
  joined_on: string;
  billing_anchor: string;
  status: StudentLifecycle;
  left_on: string | null;
  leave_reason: string | null;
  notes: string;
}

export interface StatusSummary {
  payment_status: PaymentStatus;
  due_cents: number;
  credit_cents: number;
  total_paid_cents: number;
  overdue_months: number;
  overdue_days: number;
  oldest_unpaid_start: string | null;
  oldest_unpaid_end: string | null;
  paid_until: string | null;
  days_until_expiry: number | null;
}

export interface StudentListItem {
  student: StudentRow;
  summary: StatusSummary;
  preferred_whatsapp: string;
}

export interface AllocatedCharge {
  id: number;
  period_start: string;
  period_end: string;
  amount_cents: number;
  paid_cents: number;
  remaining_cents: number;
  written_off_cents: number;
  cancelled_cents: number;
  last_paid_on: string | null;
  state: ChargeState;
  state_changed_on: string | null;
  state_note: string;
}

export interface PaymentRecord {
  id: number;
  student_id: number;
  amount_cents: number;
  paid_on: string;
  note: string;
  voided_on: string | null;
  void_reason: string | null;
  created_at: string;
}

export interface StatusEventDto {
  id: number;
  event_type: string;
  date: string;
  note: string;
}

export interface StudentDetail {
  student: StudentRow;
  summary: StatusSummary;
  preferred_whatsapp: string;
  charges: AllocatedCharge[];
  payments: PaymentRecord[];
  status_events: StatusEventDto[];
}

export interface StudentInput {
  first_name: string;
  last_name: string;
  grade: Grade;
  group_id: number | null;
  student_phone: string;
  guardian_name: string;
  guardian_phone: string;
  whatsapp: string;
  monthly_fee_cents: number;
  is_exempt: boolean;
  joined_on: string;
  billing_anchor: string;
  notes: string;
}

export interface CreateStudentInput {
  data: StudentInput;
  initial_payment_amount_cents: number | null;
  initial_payment_date: string | null;
  initial_payment_note: string | null;
}

export interface StudentFilter {
  search?: string;
  cycle?: string;
  grade?: string;
  group_id?: number | null;
  payment_status?: string;
  include_left?: boolean;
  only_left?: boolean;
}

export interface DuplicateWarning {
  id: number;
  full_name: string;
  grade: string;
  reason: "name" | "phone" | "both";
}

export interface RecordPaymentInput {
  student_id: number;
  amount_cents: number;
  paid_on: string;
  note: string;
}

export interface RecordPaymentResult {
  payment_id: number;
  detail: StudentDetail;
}

export interface AttendanceSheetRow {
  student_id: number;
  full_name: string;
  grade: Grade;
  payment_status: PaymentStatus;
  due_cents: number;
  present: boolean | null;
}

export interface AbsenceAlert {
  student_id: number;
  full_name: string;
  grade: Grade;
  group_name: string | null;
  absent_sessions: number;
  last_session_date: string;
}

export interface ExpenseDto {
  id: number;
  date: string;
  amount_cents: number;
  label: string;
}

export interface MonthlyBarPoint {
  year: number;
  month: number;
  collected_cents: number;
  expenses_cents: number;
  net_cents: number;
}

export interface MonthlyAccounting {
  year: number;
  month: number;
  is_current_month: boolean;
  due_cents: number;
  due_paid_cents: number;
  due_remaining_cents: number;
  collected_cents: number;
  losses_cents: number;
  expenses_cents: number;
  net_cents: number;
  prev_collected_cents: number;
  prev_net_cents: number;
  collected_diff_cents: number;
  net_diff_cents: number;
  expenses: ExpenseDto[];
  last_12_months: MonthlyBarPoint[];
}

export interface DashboardData {
  today: string;
  clock_check: ClockCheck;
  active_count: number;
  overdue_count: number;
  collected_this_month_cents: number;
  total_debt_cents: number;
  overdue_list: StudentListItem[];
  expiring_soon_list: StudentListItem[];
  absence_alerts: AbsenceAlert[];
}
