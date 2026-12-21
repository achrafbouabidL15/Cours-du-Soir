import { AlertTriangle } from "lucide-react";
import type { Translations } from "../i18n";
import { formatIsoToDmy } from "../lib/format";
import type { ClockCheck } from "../lib/types";

interface ClockGuardModalProps {
  check: Exclude<ClockCheck, { kind: "ok" }>;
  t: Translations;
  onConfirm: () => void;
}

export function ClockGuardModal({ check, t, onConfirm }: ClockGuardModalProps) {
  const desc =
    check.kind === "rollback"
      ? t.clockGuard.rollbackDesc
          .replace("{today}", formatIsoToDmy(check.today))
          .replace("{lastSeen}", formatIsoToDmy(check.last_seen))
      : t.clockGuard.jumpDesc
          .replace("{days}", String(check.days_jumped))
          .replace("{lastSeen}", formatIsoToDmy(check.last_seen))
          .replace("{today}", formatIsoToDmy(check.today));

  return (
    <div className="modal-backdrop">
      <div className="modal-card" style={{ maxWidth: 500 }} role="alertdialog" aria-modal="true">
        <div className="modal-header">
          <h2 className="modal-title" style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <AlertTriangle size={24} className="text-warning" aria-hidden="true" />
            <span>{t.clockGuard.title}</span>
          </h2>
        </div>
        <div className="modal-body">
          <p className="muted-paragraph">{desc}</p>
          <div className="modal-actions">
            <button type="button" className="btn btn-primary" onClick={onConfirm}>
              {t.clockGuard.confirmDate}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
