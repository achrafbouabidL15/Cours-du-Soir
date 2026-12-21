import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CheckCircle2, Languages, ShieldCheck, WifiOff } from "lucide-react";
import { Layout, type NavPage } from "./components/Layout";
import { applyDocumentDirection, dictionaries, type Language } from "./i18n";

interface AppInfo {
  name: string;
  version: string;
  platform: string;
}

export function App() {
  const [language] = useState<Language>("ar");
  const [activePage, setActivePage] = useState<NavPage>("dashboard");
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);

  const t = dictionaries[language];

  useEffect(() => {
    applyDocumentDirection(language);
  }, [language]);

  useEffect(() => {
    let active = true;
    // Works inside Tauri desktop; falls back cleanly in browser preview.
    invoke<AppInfo>("get_app_info")
      .then((info) => {
        if (active) setAppInfo(info);
      })
      .catch(() => {
        if (active) setAppInfo(null);
      });
    return () => {
      active = false;
    };
  }, []);

  const versionLabel = appInfo ? appInfo.version : "0.1.0";
  const platformLabel = appInfo ? appInfo.platform : t.meta.runtimeBrowser;

  return (
    <Layout
      t={t}
      activePage={activePage}
      onNavigate={setActivePage}
      footerInfo={`${t.meta.version} ${versionLabel}`}
    >
      <header className="page-header">
        <h1 className="page-title">{t.nav[activePage]}</h1>
      </header>

      {activePage === "dashboard" ? (
        <section className="card">
          <div className="status-pill">
            <CheckCircle2 size={18} aria-hidden="true" />
            <span>{t.phase1.badge}</span>
          </div>
          <h2 className="hero-title">{t.phase1.title}</h2>
          <p className="hero-desc">{t.phase1.description}</p>

          <div className="feature-grid">
            <div className="feature-tile">
              <div className="feature-icon" aria-hidden="true">
                <WifiOff size={20} />
              </div>
              <span>{t.phase1.offlineLabel}</span>
            </div>
            <div className="feature-tile">
              <div className="feature-icon" aria-hidden="true">
                <ShieldCheck size={20} />
              </div>
              <span>{t.phase1.singleInstanceLabel}</span>
            </div>
            <div className="feature-tile">
              <div className="feature-icon" aria-hidden="true">
                <Languages size={20} />
              </div>
              <span>{t.phase1.rtlLabel}</span>
            </div>
          </div>

          <div className="meta-row">
            <span>
              {t.meta.version}:{" "}
              <span className="meta-value">{versionLabel}</span>
            </span>
            <span>
              {t.meta.platform}:{" "}
              <span className="meta-value">{platformLabel}</span>
            </span>
          </div>
        </section>
      ) : (
        <section className="card">
          <p className="hero-desc" style={{ marginBlockEnd: 0 }}>
            {t.phase1.sectionPlaceholder}
          </p>
        </section>
      )}
    </Layout>
  );
}

export default App;
