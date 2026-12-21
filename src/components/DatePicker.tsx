import { useEffect, useRef, useState } from "react";
import { Calendar, ChevronLeft, ChevronRight } from "lucide-react";
import { MOROCCAN_MONTHS, type Language } from "../i18n";
import { formatIsoToDmy, todayIsoLocal } from "../lib/format";

interface DatePickerProps {
  value: string; // YYYY-MM-DD
  onChange: (iso: string) => void;
  language: Language;
  todayLabel: string;
  id?: string;
}

function parseParts(iso: string): { year: number; month: number; day: number } {
  const parts = iso.split("-").map(Number);
  if (parts.length === 3 && !parts.some(Number.isNaN)) {
    return { year: parts[0], month: parts[1], day: parts[2] };
  }
  const now = new Date();
  return { year: now.getFullYear(), month: now.getMonth() + 1, day: now.getDate() };
}

function daysInMonth(year: number, month: number): number {
  return new Date(year, month, 0).getDate();
}

function toIso(year: number, month: number, day: number): string {
  return `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

export function DatePicker({
  value,
  onChange,
  language,
  todayLabel,
  id,
}: DatePickerProps) {
  const [open, setOpen] = useState(false);
  const initial = parseParts(value || todayIsoLocal());
  const [viewYear, setViewYear] = useState(initial.year);
  const [viewMonth, setViewMonth] = useState(initial.month);
  const wrapRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const p = parseParts(value || todayIsoLocal());
    setViewYear(p.year);
    setViewMonth(p.month);
  }, [open, value]);

  useEffect(() => {
    function handleClick(e: MouseEvent) {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    }
    document.addEventListener("mousedown", handleClick);
    return () => document.removeEventListener("mousedown", handleClick);
  }, []);

  const totalDays = daysInMonth(viewYear, viewMonth);
  const firstDayOffset = (new Date(viewYear, viewMonth - 1, 1).getDay() + 6) % 7; // Monday first
  const weekdays =
    language === "ar"
      ? ["ن", "ث", "ر", "خ", "ج", "س", "ح"]
      : ["Lu", "Ma", "Me", "Je", "Ve", "Sa", "Di"];

  function shiftMonth(delta: number) {
    let m = viewMonth + delta;
    let y = viewYear;
    if (m < 1) {
      m = 12;
      y -= 1;
    } else if (m > 12) {
      m = 1;
      y += 1;
    }
    setViewYear(y);
    setViewMonth(m);
  }

  return (
    <div className="datepicker" ref={wrapRef}>
      <button
        id={id}
        type="button"
        className="datepicker-trigger"
        onClick={() => setOpen((o) => !o)}
      >
        <span dir="ltr">{formatIsoToDmy(value)}</span>
        <Calendar size={18} aria-hidden="true" />
      </button>

      {open && (
        <div className="datepicker-popover" role="dialog" aria-label={formatIsoToDmy(value)}>
          <div className="datepicker-header">
            <button
              type="button"
              className="icon-btn"
              onClick={() => shiftMonth(-1)}
              aria-label="prev"
            >
              {language === "ar" ? <ChevronRight size={18} /> : <ChevronLeft size={18} />}
            </button>
            <span className="datepicker-month">
              {MOROCCAN_MONTHS[language][viewMonth - 1]} {viewYear}
            </span>
            <button
              type="button"
              className="icon-btn"
              onClick={() => shiftMonth(1)}
              aria-label="next"
            >
              {language === "ar" ? <ChevronLeft size={18} /> : <ChevronRight size={18} />}
            </button>
          </div>

          <div className="datepicker-weekdays">
            {weekdays.map((wd) => (
              <span key={wd}>{wd}</span>
            ))}
          </div>

          <div className="datepicker-days">
            {Array.from({ length: firstDayOffset }).map((_, i) => (
              <span key={`empty-${i}`} />
            ))}
            {Array.from({ length: totalDays }).map((_, i) => {
              const day = i + 1;
              const iso = toIso(viewYear, viewMonth, day);
              const selected = iso === value;
              const isToday = iso === todayIsoLocal();
              return (
                <button
                  key={iso}
                  type="button"
                  className={`datepicker-day ${selected ? "selected" : ""} ${
                    isToday ? "today" : ""
                  }`}
                  onClick={() => {
                    onChange(iso);
                    setOpen(false);
                  }}
                >
                  {day}
                </button>
              );
            })}
          </div>

          <div className="datepicker-footer">
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={() => {
                onChange(todayIsoLocal());
                setOpen(false);
              }}
            >
              {todayLabel}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
