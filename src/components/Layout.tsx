import type { ReactNode } from "react";
import {
  BookOpen,
  CalendarCheck,
  Home,
  Settings,
  UserMinus,
  Users,
  Wallet,
} from "lucide-react";
import type { Translations } from "../i18n";

export type NavPage =
  | "dashboard"
  | "students"
  | "attendance"
  | "accounting"
  | "left"
  | "settings";

interface LayoutProps {
  t: Translations;
  activePage: NavPage;
  onNavigate: (page: NavPage) => void;
  footerInfo: string;
  children: ReactNode;
}

const NAV_ITEMS: { id: NavPage; icon: typeof Home }[] = [
  { id: "dashboard", icon: Home },
  { id: "students", icon: Users },
  { id: "attendance", icon: CalendarCheck },
  { id: "accounting", icon: Wallet },
  { id: "left", icon: UserMinus },
  { id: "settings", icon: Settings },
];

export function Layout({
  t,
  activePage,
  onNavigate,
  footerInfo,
  children,
}: LayoutProps) {
  return (
    <div className="app-shell">
      <aside className="sidebar" aria-label={t.appName}>
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">
            <BookOpen size={24} />
          </div>
          <div className="brand-text">
            <span className="brand-title">{t.appName}</span>
            <span className="brand-subtitle">{t.appSubtitle}</span>
          </div>
        </div>

        <nav className="nav-list">
          {NAV_ITEMS.map(({ id, icon: Icon }) => (
            <button
              key={id}
              type="button"
              className="nav-item"
              aria-current={activePage === id ? "page" : undefined}
              onClick={() => onNavigate(id)}
            >
              <Icon size={21} aria-hidden="true" />
              <span>{t.nav[id]}</span>
            </button>
          ))}
        </nav>

        <div className="sidebar-footer">{footerInfo}</div>
      </aside>

      <main className="main-content">{children}</main>
    </div>
  );
}
