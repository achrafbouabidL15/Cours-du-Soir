import ar from "./ar.json";
import fr from "./fr.json";

export type Language = "ar" | "fr";

export type Translations = typeof ar;

export const dictionaries: Record<Language, Translations> = {
  ar,
  fr,
};

export const MOROCCAN_MONTHS: Record<Language, readonly string[]> = {
  ar: [
    "يناير",
    "فبراير",
    "مارس",
    "أبريل",
    "ماي",
    "يونيو",
    "يوليوز",
    "غشت",
    "شتنبر",
    "أكتوبر",
    "نونبر",
    "دجنبر",
  ],
  fr: [
    "Janvier",
    "Février",
    "Mars",
    "Avril",
    "Mai",
    "Juin",
    "Juillet",
    "Août",
    "Septembre",
    "Octobre",
    "Novembre",
    "Décembre",
  ],
};

export function applyDocumentDirection(lang: Language): void {
  const dir = lang === "ar" ? "rtl" : "ltr";
  document.documentElement.lang = lang;
  document.documentElement.dir = dir;
}
