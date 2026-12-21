import type { Cycle, Grade } from "./types";

/** Formats integer centimes as dirham display string (e.g. 20000 -> "200 درهم"). */
export function formatMoney(cents: number, currencyLabel: string): string {
  const neg = cents < 0;
  const abs = Math.abs(Math.trunc(cents));
  const dirhams = Math.floor(abs / 100);
  const rem = abs % 100;
  const num = rem === 0 ? `${dirhams}` : `${dirhams}.${String(rem).padStart(2, "0")}`;
  return `${neg ? "-" : ""}${num} ${currencyLabel}`;
}

/** Formats integer centimes into plain input text (e.g. 20000 -> "200", 15050 -> "150.50"). */
export function centsToInput(cents: number): string {
  const abs = Math.abs(Math.trunc(cents));
  const dirhams = Math.floor(abs / 100);
  const rem = abs % 100;
  return rem === 0 ? `${dirhams}` : `${dirhams}.${String(rem).padStart(2, "0")}`;
}

/** Parses dirham text strictly via string digits (no floating-point rounding). */
export function parseMadInputToCents(input: string): number | null {
  const cleaned = input.trim().replace(/\s+/g, "").replace(",", ".");
  if (!cleaned) return null;
  if (!/^\d+(\.\d{1,2})?$/.test(cleaned)) return null;
  const [intPart, fracPart = ""] = cleaned.split(".");
  const dirhams = Number(intPart);
  const centimes = fracPart.length === 0 ? 0 : fracPart.length === 1 ? Number(fracPart) * 10 : Number(fracPart);
  if (!Number.isSafeInteger(dirhams) || !Number.isSafeInteger(centimes)) return null;
  return dirhams * 100 + centimes;
}

/** Formats ISO date `YYYY-MM-DD` as `dd/mm/yyyy` with 0-9 digits. */
export function formatIsoToDmy(iso: string | null | undefined): string {
  if (!iso) return "—";
  const parts = iso.split("-");
  if (parts.length !== 3) return iso;
  return `${parts[2]}/${parts[1]}/${parts[0]}`;
}

export function todayIsoLocal(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

export function cycleFromGrade(grade: Grade): Cycle {
  if (["1", "2", "3", "4", "5", "6"].includes(grade)) return "primary";
  if (["m1", "m2", "m3"].includes(grade)) return "middle";
  return "high";
}

export const GRADES_BY_CYCLE: Record<Cycle, readonly Grade[]> = {
  primary: ["1", "2", "3", "4", "5", "6"],
  middle: ["m1", "m2", "m3"],
  high: ["tc", "1bac", "2bac"],
};

export function mapErrorKey(err: unknown, errorDict: Record<string, string>): string {
  const raw = err instanceof Error ? err.message : String(err);
  const key = raw.includes(":") ? raw.split(":").slice(1).join(":").trim() : raw.trim();
  return errorDict[key] ?? errorDict.generic ?? raw;
}
