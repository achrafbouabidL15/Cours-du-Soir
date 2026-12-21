import {
  AlertCircle,
  CheckCircle2,
  Clock,
  PauseCircle,
  ShieldCheck,
  UserMinus,
} from "lucide-react";
import type { Translations } from "../i18n";
import type { PaymentStatus } from "../lib/types";

interface StatusBadgeProps {
  status: PaymentStatus;
  t: Translations;
}

const ICONS: Record<PaymentStatus, typeof CheckCircle2> = {
  overdue: AlertCircle,
  expiring_soon: Clock,
  paid: CheckCircle2,
  paused: PauseCircle,
  exempt: ShieldCheck,
  left: UserMinus,
};

export function StatusBadge({ status, t }: StatusBadgeProps) {
  const Icon = ICONS[status];
  return (
    <span className={`badge badge-${status}`}>
      <Icon size={16} aria-hidden="true" />
      <span>{t.status[status]}</span>
    </span>
  );
}
