import { useEffect, useState } from "react";
import {
  Archive,
  Check,
  Download,
  KeyRound,
  Lock,
  Plus,
  RotateCcw,
  Sun,
  Unlock,
  Upload,
} from "lucide-react";
import { DatePicker } from "../components/DatePicker";
import { Modal } from "../components/Modal";
import type { Language, Translations } from "../i18n";
import { api } from "../lib/api";
import {
  centsToInput,
  formatIsoToDmy,
  mapErrorKey,
  parseMadInputToCents,
  todayIsoLocal,
} from "../lib/format";
import type {
  AppSettings,
  GroupDto,
  PausePaidChoice,
  PauseUnpaidChoice,
  StudentListItem,
  UpdateSettingsInput,
} from "../lib/types";

interface SettingsProps {
  settings: AppSettings;
  groups: GroupDto[];
  allStudents: StudentListItem[];
  language: Language;
  t: Translations;
  onLanguageChange: (lang: Language) => Promise<void>;
  onSaveSettings: (input: UpdateSettingsInput) => Promise<void>;
  onGroupsChanged: (groups: GroupDto[]) => void;
  onBackupRestored: () => Promise<void>;
  onSettingsRefresh: () => Promise<void>;
  onHolidayChanged: (message: string) => Promise<void>;
  onToast: (msg: string) => void;
  onError: (err: unknown) => void;
}

export function Settings({
  settings,
  groups,
  allStudents,
  language,
  t,
  onLanguageChange,
  onSaveSettings,
  onGroupsChanged,
  onBackupRestored,
  onSettingsRefresh,
  onHolidayChanged,
  onToast,
  onError,
}: SettingsProps) {
  const [primaryFee, setPrimaryFee] = useState(
    centsToInput(settings.fee_primary_cents)
  );
  const [middleFee, setMiddleFee] = useState(
    centsToInput(settings.fee_middle_cents)
  );
  const [highFee, setHighFee] = useState(centsToInput(settings.fee_high_cents));
  const [graceDays, setGraceDays] = useState(String(settings.grace_days));
  const [warnDays, setWarnDays] = useState(String(settings.warn_days));
  const [waRemAr, setWaRemAr] = useState(settings.wa_reminder_ar);
  const [waRemFr, setWaRemFr] = useState(settings.wa_reminder_fr);
  const [waRecAr, setWaRecAr] = useState(settings.wa_receipt_ar);
  const [waRecFr, setWaRecFr] = useState(settings.wa_receipt_fr);
  const [savingMain, setSavingMain] = useState(false);

  // Sync local inputs when settings reload (e.g. after backup restore)
  useEffect(() => {
    setPrimaryFee(centsToInput(settings.fee_primary_cents));
    setMiddleFee(centsToInput(settings.fee_middle_cents));
    setHighFee(centsToInput(settings.fee_high_cents));
    setGraceDays(String(settings.grace_days));
    setWarnDays(String(settings.warn_days));
    setWaRemAr(settings.wa_reminder_ar);
    setWaRemFr(settings.wa_reminder_fr);
    setWaRecAr(settings.wa_receipt_ar);
    setWaRecFr(settings.wa_receipt_fr);
  }, [settings]);

  // Groups
  const [newGroupName, setNewGroupName] = useState("");
  const [newGroupDays, setNewGroupDays] = useState("");
  const [newGroupTime, setNewGroupTime] = useState("");

  // PIN
  const [pinInput, setPinInput] = useState("");
  const [pinDisableInput, setPinDisableInput] = useState("");
  const [recoveryCodeModal, setRecoveryCodeModal] = useState<string | null>(
    null
  );

  // Backup restore confirmation
  const [confirmRestoreOpen, setConfirmRestoreOpen] = useState(false);

  // Holiday
  const activeStudents = allStudents.filter(
    (s) => s.student.status === "active"
  );
  const pausedStudents = allStudents.filter(
    (s) => s.student.status === "paused"
  );
  const [holidayModal, setHolidayModal] = useState<"start" | "end" | null>(
    null
  );
  const [holidayDate, setHolidayDate] = useState(todayIsoLocal());
  const [holidayNote, setHolidayNote] = useState("");
  const [holidayUnpaid, setHolidayUnpaid] =
    useState<PauseUnpaidChoice>("keep_as_debt");
  const [holidayPaid, setHolidayPaid] =
    useState<PausePaidChoice>("keep_counted");
  const [selectedIds, setSelectedIds] = useState<number[]>([]);

  async function handleSaveMain(e: React.FormEvent) {
    e.preventDefault();
    const p = parseMadInputToCents(primaryFee);
    const m = parseMadInputToCents(middleFee);
    const h = parseMadInputToCents(highFee);
    const g = Number.parseInt(graceDays, 10);
    const w = Number.parseInt(warnDays, 10);
    if (
      p === null ||
      m === null ||
      h === null ||
      Number.isNaN(g) ||
      g < 0 ||
      Number.isNaN(w) ||
      w < 0
    ) {
      onToast(t.errors.invalid_amount);
      return;
    }
    setSavingMain(true);
    try {
      await onSaveSettings({
        language,
        fee_primary_cents: p,
        fee_middle_cents: m,
        fee_high_cents: h,
        grace_days: g,
        warn_days: w,
        wa_reminder_ar: waRemAr,
        wa_reminder_fr: waRemFr,
        wa_receipt_ar: waRecAr,
        wa_receipt_fr: waRecFr,
      });
      onToast(t.toasts.settingsSaved);
    } catch (err) {
      onError(err);
    } finally {
      setSavingMain(false);
    }
  }

  async function handleAddGroup(e: React.FormEvent) {
    e.preventDefault();
    if (!newGroupName.trim()) {
      onToast(t.errors.group_name_required);
      return;
    }
    try {
      const updated = await api.createGroup(
        newGroupName.trim(),
        newGroupDays.trim(),
        newGroupTime.trim()
      );
      onGroupsChanged(updated);
      setNewGroupName("");
      setNewGroupDays("");
      setNewGroupTime("");
    } catch (err) {
      onError(err);
    }
  }

  async function handleArchiveGroup(id: number) {
    try {
      const updated = await api.archiveGroup(id);
      onGroupsChanged(updated);
    } catch (err) {
      onError(err);
    }
  }

  async function handleEnablePin() {
    try {
      const code = await api.enablePin(pinInput);
      setPinInput("");
      setRecoveryCodeModal(code);
      await onSettingsRefresh();
    } catch (err) {
      onToast(mapErrorKey(err, t.errors));
    }
  }

  async function handleDisablePin() {
    try {
      await api.disablePin(pinDisableInput);
      setPinDisableInput("");
      await onSettingsRefresh();
      onToast(t.toasts.pinDisabled);
    } catch (err) {
      onToast(mapErrorKey(err, t.errors));
    }
  }

  async function handleExportBackup() {
    try {
      const saved = await api.exportBackup();
      if (saved) {
        await onSettingsRefresh();
        onToast(t.toasts.backupSaved);
      }
    } catch (err) {
      onError(err);
    }
  }

  async function handleConfirmRestore() {
    setConfirmRestoreOpen(false);
    try {
      const safetyPath = await api.restoreBackup();
      if (safetyPath) {
        await onBackupRestored();
        onToast(t.toasts.backupRestored);
      }
    } catch (err) {
      onError(err);
    }
  }

  function openStartHoliday() {
    setHolidayDate(todayIsoLocal());
    setHolidayNote("");
    setHolidayUnpaid("keep_as_debt");
    setHolidayPaid("keep_counted");
    setSelectedIds(activeStudents.map((s) => s.student.id));
    setHolidayModal("start");
  }

  function openEndHoliday() {
    setHolidayDate(todayIsoLocal());
    setHolidayNote("");
    setSelectedIds(pausedStudents.map((s) => s.student.id));
    setHolidayModal("end");
  }

  function toggleStudentId(id: number) {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  }

  async function handleConfirmHolidayStart() {
    try {
      const count = await api.holidayPause({
        pauseDate: holidayDate,
        unpaidChoice: holidayUnpaid,
        paidChoice: holidayPaid,
        note: holidayNote,
        studentIds: selectedIds,
      });
      setHolidayModal(null);
      await onHolidayChanged(
        t.toasts.holidayStarted.replace("{n}", String(count))
      );
    } catch (err) {
      onError(err);
    }
  }

  async function handleConfirmHolidayEnd() {
    try {
      const count = await api.holidayResume(
        holidayDate,
        selectedIds,
        holidayNote
      );
      setHolidayModal(null);
      await onHolidayChanged(
        t.toasts.holidayEnded.replace("{n}", String(count))
      );
    } catch (err) {
      onError(err);
    }
  }

  return (
    <div className="stack-lg">
      <header className="page-header">
        <h1 className="page-title">{t.nav.settings}</h1>
      </header>

      {/* Language */}
      <section className="card stack-md">
        <h2 className="section-title">{t.settings.languageSection}</h2>
        <div className="choice-grid">
          <button
            type="button"
            className={`choice-card ${language === "ar" ? "selected" : ""}`}
            onClick={() => onLanguageChange("ar")}
          >
            <span>{t.settings.arabic}</span>
            {language === "ar" && <Check size={20} />}
          </button>
          <button
            type="button"
            className={`choice-card ${language === "fr" ? "selected" : ""}`}
            onClick={() => onLanguageChange("fr")}
          >
            <span>{t.settings.french}</span>
            {language === "fr" && <Check size={20} />}
          </button>
        </div>
      </section>

      {/* Fees, Grace, Warning & WhatsApp Templates */}
      <form className="card stack-md" onSubmit={handleSaveMain}>
        <h2 className="section-title">{t.settings.feesSection}</h2>
        <div className="form-grid">
          <div className="field">
            <label htmlFor="set-fp">
              {t.cycles.primary} ({t.currency})
            </label>
            <input
              id="set-fp"
              type="text"
              inputMode="decimal"
              dir="ltr"
              className="input"
              value={primaryFee}
              onChange={(e) => setPrimaryFee(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="set-fm">
              {t.cycles.middle} ({t.currency})
            </label>
            <input
              id="set-fm"
              type="text"
              inputMode="decimal"
              dir="ltr"
              className="input"
              value={middleFee}
              onChange={(e) => setMiddleFee(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="set-fh">
              {t.cycles.high} ({t.currency})
            </label>
            <input
              id="set-fh"
              type="text"
              inputMode="decimal"
              dir="ltr"
              className="input"
              value={highFee}
              onChange={(e) => setHighFee(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="set-grace">{t.settings.graceDays}</label>
            <input
              id="set-grace"
              type="number"
              min="0"
              dir="ltr"
              className="input"
              value={graceDays}
              onChange={(e) => setGraceDays(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="set-warn">{t.settings.warnDays}</label>
            <input
              id="set-warn"
              type="number"
              min="0"
              dir="ltr"
              className="input"
              value={warnDays}
              onChange={(e) => setWarnDays(e.target.value)}
            />
          </div>
        </div>

        <div className="form-divider">
          <strong>{t.settings.waSection}</strong>
          <div className="field-hint">{t.settings.waHint}</div>
        </div>

        <div className="form-grid">
          <div className="field">
            <label htmlFor="wa-rem-ar">{t.settings.waReminderAr}</label>
            <textarea
              id="wa-rem-ar"
              className="textarea"
              rows={2}
              dir="rtl"
              value={waRemAr}
              onChange={(e) => setWaRemAr(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="wa-rem-fr">{t.settings.waReminderFr}</label>
            <textarea
              id="wa-rem-fr"
              className="textarea"
              rows={2}
              dir="ltr"
              value={waRemFr}
              onChange={(e) => setWaRemFr(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="wa-rec-ar">{t.settings.waReceiptAr}</label>
            <textarea
              id="wa-rec-ar"
              className="textarea"
              rows={2}
              dir="rtl"
              value={waRecAr}
              onChange={(e) => setWaRecAr(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="wa-rec-fr">{t.settings.waReceiptFr}</label>
            <textarea
              id="wa-rec-fr"
              className="textarea"
              rows={2}
              dir="ltr"
              value={waRecFr}
              onChange={(e) => setWaRecFr(e.target.value)}
            />
          </div>
        </div>

        <div className="modal-actions">
          <button
            type="submit"
            className="btn btn-primary btn-lg"
            disabled={savingMain}
          >
            {t.settings.saveSettings}
          </button>
        </div>
      </form>

      {/* Groups */}
      <section className="card stack-md">
        <h2 className="section-title">{t.settings.groupsSection}</h2>
        <form className="form-grid" onSubmit={handleAddGroup}>
          <div className="field">
            <label htmlFor="grp-name">{t.settings.groupName}</label>
            <input
              id="grp-name"
              type="text"
              className="input"
              value={newGroupName}
              onChange={(e) => setNewGroupName(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="grp-days">{t.settings.groupDays}</label>
            <input
              id="grp-days"
              type="text"
              className="input"
              value={newGroupDays}
              onChange={(e) => setNewGroupDays(e.target.value)}
            />
          </div>
          <div className="field">
            <label htmlFor="grp-time">{t.settings.groupTime}</label>
            <input
              id="grp-time"
              type="text"
              className="input"
              value={newGroupTime}
              onChange={(e) => setNewGroupTime(e.target.value)}
            />
          </div>
          <div className="field" style={{ justifyContent: "flex-end" }}>
            <button type="submit" className="btn btn-primary">
              <Plus size={18} aria-hidden="true" />
              <span>{t.settings.addGroup}</span>
            </button>
          </div>
        </form>

        {groups.length === 0 ? (
          <div className="muted">{t.settings.noGroups}</div>
        ) : (
          <div className="row-list">
            {groups.map((g) => (
              <div key={g.id} className="due-row">
                <div className="due-row-main" style={{ cursor: "default" }}>
                  <div className="due-name">{g.name}</div>
                  <div className="due-meta">
                    {g.days && <span>{g.days}</span>}
                    {g.days && g.time && <span>•</span>}
                    {g.time && <span>{g.time}</span>}
                  </div>
                </div>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => handleArchiveGroup(g.id)}
                >
                  <Archive size={16} aria-hidden="true" />
                  <span>{t.settings.archiveGroup}</span>
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Collective Holiday */}
      <section className="card stack-md">
        <h2 className="section-title">
          <Sun size={22} aria-hidden="true" />
          <span>{t.settings.holidaySection}</span>
        </h2>

        {settings.active_holiday_started_on ? (
          <div className="stack-sm">
            <div className="info-line">
              {t.settings.holidayActive.replace(
                "{date}",
                formatIsoToDmy(settings.active_holiday_started_on)
              )}
            </div>
            <div className="action-group">
              <button
                type="button"
                className="btn btn-primary"
                onClick={openEndHoliday}
              >
                <RotateCcw size={18} aria-hidden="true" />
                <span>{t.settings.endHoliday}</span>
              </button>
            </div>
          </div>
        ) : (
          <div className="action-group">
            <button
              type="button"
              className="btn btn-secondary"
              disabled={activeStudents.length === 0}
              onClick={openStartHoliday}
            >
              <Sun size={18} aria-hidden="true" />
              <span>{t.settings.startHoliday}</span>
            </button>
            {pausedStudents.length > 0 && (
              <button
                type="button"
                className="btn btn-primary"
                onClick={openEndHoliday}
              >
                <RotateCcw size={18} aria-hidden="true" />
                <span>{t.settings.endHoliday}</span>
              </button>
            )}
          </div>
        )}
      </section>

      {/* Backup & Restore */}
      <section className="card stack-md">
        <h2 className="section-title">{t.settings.backupSection}</h2>
        <p className="muted-paragraph">{t.settings.backupAutoHint}</p>
        <div className="info-line">
          {t.settings.lastExternalBackup}:{" "}
          <strong dir="ltr">
            {settings.last_external_backup_on
              ? formatIsoToDmy(settings.last_external_backup_on)
              : t.settings.neverBackedUp}
          </strong>
        </div>
        <div className="action-group">
          <button
            type="button"
            className="btn btn-primary"
            onClick={handleExportBackup}
          >
            <Download size={19} aria-hidden="true" />
            <span>{t.settings.exportBackupBtn}</span>
          </button>
          <button
            type="button"
            className="btn btn-secondary"
            onClick={() => setConfirmRestoreOpen(true)}
          >
            <Upload size={19} aria-hidden="true" />
            <span>{t.settings.restoreBackupBtn}</span>
          </button>
        </div>
      </section>

      {/* PIN */}
      <section className="card stack-md">
        <h2 className="section-title">
          {settings.pin_enabled ? (
            <Lock size={22} aria-hidden="true" />
          ) : (
            <Unlock size={22} aria-hidden="true" />
          )}
          <span>{t.settings.pinSection}</span>
        </h2>

        <div className="info-line">
          {settings.pin_enabled
            ? t.settings.pinStatusEnabled
            : t.settings.pinStatusDisabled}
        </div>

        {!settings.pin_enabled ? (
          <div className="inline-form">
            <input
              type="password"
              inputMode="numeric"
              dir="ltr"
              className="input"
              placeholder={t.settings.pinNewLabel}
              value={pinInput}
              onChange={(e) => setPinInput(e.target.value)}
            />
            <button
              type="button"
              className="btn btn-primary"
              onClick={handleEnablePin}
            >
              <KeyRound size={18} aria-hidden="true" />
              <span>{t.settings.pinEnableBtn}</span>
            </button>
          </div>
        ) : (
          <div className="inline-form">
            <input
              type="password"
              inputMode="numeric"
              dir="ltr"
              className="input"
              placeholder={t.settings.pinCurrentLabel}
              value={pinDisableInput}
              onChange={(e) => setPinDisableInput(e.target.value)}
            />
            <button
              type="button"
              className="btn btn-danger-outline"
              onClick={handleDisablePin}
            >
              <Unlock size={18} aria-hidden="true" />
              <span>{t.settings.pinDisableBtn}</span>
            </button>
          </div>
        )}
      </section>

      {/* Recovery code shown once */}
      {recoveryCodeModal && (
        <Modal
          title={t.settings.recoveryCodeTitle}
          closeLabel={t.common.close}
          onClose={() => setRecoveryCodeModal(null)}
          maxWidth={460}
        >
          <div className="stack-md">
            <p className="muted-paragraph">{t.settings.recoveryCodeHint}</p>
            <div className="recovery-code-box" dir="ltr">
              {recoveryCodeModal}
            </div>
            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => setRecoveryCodeModal(null)}
              >
                {t.common.close}
              </button>
            </div>
          </div>
        </Modal>
      )}

      {/* Restore confirmation modal */}
      {confirmRestoreOpen && (
        <Modal
          title={t.settings.restoreBackupBtn}
          closeLabel={t.common.close}
          onClose={() => setConfirmRestoreOpen(false)}
          maxWidth={460}
        >
          <div className="stack-md">
            <p className="muted-paragraph">{t.settings.restoreConfirmDesc}</p>
            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => setConfirmRestoreOpen(false)}
              >
                {t.common.cancel}
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={handleConfirmRestore}
              >
                {t.common.confirm}
              </button>
            </div>
          </div>
        </Modal>
      )}

      {/* Holiday Modal */}
      {holidayModal && (
        <Modal
          title={
            holidayModal === "start"
              ? t.settings.startHoliday
              : t.settings.endHoliday
          }
          closeLabel={t.common.close}
          onClose={() => setHolidayModal(null)}
          maxWidth={560}
        >
          <div className="stack-md">
            <div className="field">
              <label>
                {holidayModal === "start"
                  ? t.lifecycle.pauseDate
                  : t.lifecycle.resumeDate}
              </label>
              <DatePicker
                value={holidayDate}
                onChange={setHolidayDate}
                language={language}
                todayLabel={t.common.today}
              />
            </div>

            {holidayModal === "start" && (
              <>
                <div className="field">
                  <label>{t.lifecycle.unpaidChoiceLabel}</label>
                  <div className="radio-stack">
                    <label className="radio-card">
                      <input
                        type="radio"
                        name="h_unpaid"
                        checked={holidayUnpaid === "keep_as_debt"}
                        onChange={() => setHolidayUnpaid("keep_as_debt")}
                      />
                      <span>{t.lifecycle.keepAsDebt}</span>
                    </label>
                    <label className="radio-card">
                      <input
                        type="radio"
                        name="h_unpaid"
                        checked={holidayUnpaid === "cancel"}
                        onChange={() => setHolidayUnpaid("cancel")}
                      />
                      <span>{t.lifecycle.cancelCharge}</span>
                    </label>
                  </div>
                </div>

                <div className="field">
                  <label>{t.lifecycle.paidChoiceLabel}</label>
                  <div className="radio-stack">
                    <label className="radio-card">
                      <input
                        type="radio"
                        name="h_paid"
                        checked={holidayPaid === "keep_counted"}
                        onChange={() => setHolidayPaid("keep_counted")}
                      />
                      <span>{t.lifecycle.keepCounted}</span>
                    </label>
                    <label className="radio-card">
                      <input
                        type="radio"
                        name="h_paid"
                        checked={holidayPaid === "convert_to_credit"}
                        onChange={() => setHolidayPaid("convert_to_credit")}
                      />
                      <span>{t.lifecycle.convertToCredit}</span>
                    </label>
                  </div>
                </div>
              </>
            )}

            <div className="field">
              <label>
                {t.lifecycle.note}{" "}
                <span className="field-hint">({t.common.optional})</span>
              </label>
              <input
                type="text"
                className="input"
                value={holidayNote}
                onChange={(e) => setHolidayNote(e.target.value)}
              />
            </div>

            <div className="field">
              <div className="checklist-header">
                <label>{t.nav.students}</label>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => {
                    const source =
                      holidayModal === "start" ? activeStudents : pausedStudents;
                    setSelectedIds(source.map((s) => s.student.id));
                  }}
                >
                  {t.common.selectAll}
                </button>
              </div>
              <div className="checklist-box">
                {(holidayModal === "start"
                  ? activeStudents
                  : pausedStudents
                ).map((item) => (
                  <label key={item.student.id} className="checkbox-label">
                    <input
                      type="checkbox"
                      checked={selectedIds.includes(item.student.id)}
                      onChange={() => toggleStudentId(item.student.id)}
                    />
                    <span>
                      {item.student.first_name} {item.student.last_name} —{" "}
                      {t.grades[item.student.grade]}
                    </span>
                  </label>
                ))}
              </div>
            </div>

            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => setHolidayModal(null)}
              >
                {t.common.cancel}
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={
                  holidayModal === "start"
                    ? handleConfirmHolidayStart
                    : handleConfirmHolidayEnd
                }
              >
                {t.common.confirm}
              </button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
