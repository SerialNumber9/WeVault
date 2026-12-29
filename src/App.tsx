import { useCallback, useEffect, useState } from "react";
import { RefreshCw, Search } from "lucide-react";
import { api, isTauriEnv } from "./api";
import { ArchiveView } from "./components/ArchiveView";
import { CommandPalette } from "./components/CommandPalette";
import { DashboardView } from "./components/DashboardView";
import { DedupView } from "./components/DedupView";
import { ExplorerView } from "./components/ExplorerView";
import { RulesView } from "./components/RulesView";
import { SettingsView } from "./components/SettingsView";
import { Sidebar } from "./components/Sidebar";
import type {
  AppSettings,
  DashboardStats,
  LiveWatcherStatus,
  NavTab,
  TaskProgress,
  WeChatDetectionResult,
} from "./types";
import { formatDateTime } from "./utils/format";

interface ToastState {
  message: string;
  type: "info" | "success" | "error";
}

const TAB_TITLES: Record<NavTab, string> = {
  dashboard: "空间体检与总览",
  explorer: "微信文件检索",
  archive: "超期文件归档",
  dedup: "无损去重与隔离区",
  rules: "智能打标规则",
  settings: "路径与设置",
};

function resolveEffectiveTheme(theme: string | undefined): "light" | "dark" {
  if (theme === "dark") return "dark";
  if (theme === "light") return "light";
  if (
    typeof window !== "undefined" &&
    window.matchMedia?.("(prefers-color-scheme: dark)").matches
  ) {
    return "dark";
  }
  return "light";
}

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("dashboard");
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [detection, setDetection] = useState<WeChatDetectionResult | null>(null);
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [watcherStatus, setWatcherStatus] = useState<LiveWatcherStatus | null>(
    null
  );
  const [scanning, setScanning] = useState(false);
  const [progress, setProgress] = useState<TaskProgress | null>(null);
  const [refreshSignal, setRefreshSignal] = useState(0);
  const [focusSearchSignal, setFocusSearchSignal] = useState(0);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [toast, setToast] = useState<ToastState | null>(null);

  const effectiveTheme = resolveEffectiveTheme(settings?.theme);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", effectiveTheme);
  }, [effectiveTheme]);

  const notify = useCallback(
    (message: string, type: "info" | "success" | "error" = "info") => {
      setToast({ message, type });
    },
    []
  );

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 4600);
    return () => clearTimeout(t);
  }, [toast]);

  const refreshOverview = useCallback(async () => {
    try {
      const [s, d, st, ws] = await Promise.all([
        api.getSettings(),
        api.detectWechat(),
        api.getDashboardStats(),
        api.getWatcherStatus(),
      ]);
      setSettings(s);
      setDetection(d);
      setStats(st);
      setWatcherStatus(ws);
    } catch (err) {
      notify(`加载数据失败：${String(err)}`, "error");
    }
  }, [notify]);

  const handleScan = useCallback(async () => {
    setScanning(true);
    try {
      const summary = await api.scanFiles();
      await refreshOverview();
      setRefreshSignal((v) => v + 1);
      const parts = [
        `微信 ${summary.scanned_wechat_files} 个`,
        `归档库 ${summary.scanned_archived_files} 个`,
      ];
      if (summary.content_indexed > 0) {
        parts.push(`全文索引 ${summary.content_indexed} 篇`);
      }
      if (summary.rules_applied > 0) {
        parts.push(`自动打标 ${summary.rules_applied} 个`);
      }
      notify(
        `扫描完成：${parts.join("，")}（耗时 ${(summary.duration_ms / 1000).toFixed(1)}s）`,
        "success"
      );
    } catch (err) {
      notify(`扫描失败：${String(err)}`, "error");
    } finally {
      setScanning(false);
      setTimeout(() => setProgress(null), 800);
    }
  }, [notify, refreshOverview]);

  const handleToggleTheme = useCallback(async () => {
    if (!settings) return;
    const nextTheme = effectiveTheme === "dark" ? "light" : "dark";
    const next = { ...settings, theme: nextTheme };
    setSettings(next);
    try {
      await api.saveSettings(next);
    } catch {
      // ignore outside tauri
    }
  }, [settings, effectiveTheme]);

  useEffect(() => {
    if (!isTauriEnv()) return;
    let active = true;
    const unlisteners: (() => void)[] = [];

    (async () => {
      const u1 = await api.onProgress((p) => {
        if (!active) return;
        setProgress(p);
        if (p.percent >= 100) {
          setTimeout(() => {
            if (active) setProgress(null);
          }, 1200);
        }
      });
      unlisteners.push(u1);

      const u2 = await api.onTrayAction((action) => {
        if (!active) return;
        if (action === "scan") {
          handleScan();
        } else if (action === "archive") {
          setActiveTab("archive");
        }
      });
      unlisteners.push(u2);

      const u3 = await api.onAutoArchiveCompleted((res) => {
        if (!active) return;
        refreshOverview();
        setRefreshSignal((v) => v + 1);
        if (res.moved_count + res.copied_count > 0) {
          notify(
            `后台定时归档已完成：自动整理 ${res.moved_count + res.copied_count} 个超期文件`,
            "success"
          );
        }
      });
      unlisteners.push(u3);

      const u4 = await api.onLiveIndexed((fileName) => {
        if (!active) return;
        refreshOverview();
        setRefreshSignal((v) => v + 1);
        notify(`实时监听已索引新文件：${fileName}`, "info");
      });
      unlisteners.push(u4);
    })();

    return () => {
      active = false;
      unlisteners.forEach((u) => u());
    };
  }, [handleScan, notify, refreshOverview]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (e.key === "F5") {
        e.preventDefault();
        if (!scanning) handleScan();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [scanning, handleScan]);

  useEffect(() => {
    let mounted = true;
    (async () => {
      try {
        const [s, d, st, ws] = await Promise.all([
          api.getSettings(),
          api.detectWechat(),
          api.getDashboardStats(),
          api.getWatcherStatus(),
        ]);
        if (!mounted) return;
        setSettings(s);
        setDetection(d);
        setStats(st);
        setWatcherStatus(ws);
        if (s.auto_scan_on_startup && isTauriEnv()) {
          setScanning(true);
          try {
            await api.scanFiles();
            if (!mounted) return;
            const [d2, st2, ws2] = await Promise.all([
              api.detectWechat(),
              api.getDashboardStats(),
              api.getWatcherStatus(),
            ]);
            if (!mounted) return;
            setDetection(d2);
            setStats(st2);
            setWatcherStatus(ws2);
            setRefreshSignal((v) => v + 1);
          } finally {
            if (mounted) {
              setScanning(false);
              setTimeout(() => setProgress(null), 800);
            }
          }
        }
      } catch (err) {
        if (mounted) {
          notify(`启动加载失败：${String(err)}`, "error");
        }
      }
    })();
    return () => {
      mounted = false;
    };
  }, [notify]);

  const handleDataChanged = useCallback(() => {
    refreshOverview();
    setRefreshSignal((v) => v + 1);
  }, [refreshOverview]);

  return (
    <div className="app-shell">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        stats={stats}
        scanning={scanning}
        effectiveTheme={effectiveTheme}
        onToggleTheme={handleToggleTheme}
        onScan={handleScan}
      />

      <div className="main-wrap">
        <header className="wx-topbar">
          <div className="wx-topbar-left">
            <span className="wx-topbar-title">{TAB_TITLES[activeTab]}</span>
            <span className="watcher-chip">
              <span
                className={`pulse-dot ${watcherStatus?.active ? "" : "off"}`}
              />
              <span>
                {watcherStatus?.active
                  ? `实时监听中 · ${watcherStatus.watched_dirs} 目录`
                  : "监听未开启"}
              </span>
            </span>
            {stats?.last_scan_at && (
              <span
                className="num"
                style={{ fontSize: 11.5, color: "var(--text-muted)" }}
              >
                同步于 {formatDateTime(stats.last_scan_at)}
              </span>
            )}
          </div>

          <div className="wx-topbar-right">
            <button
              className="wx-search-pill"
              onClick={() => setPaletteOpen(true)}
            >
              <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                <Search size={13} />
                <span>搜索文件、正文或命令</span>
              </span>
              <kbd className="palette-kbd">Ctrl K</kbd>
            </button>
            <button
              className="btn btn-sm"
              onClick={handleScan}
              disabled={scanning}
            >
              <RefreshCw size={13} className={scanning ? "spin" : ""} />
              <span>{scanning ? "扫描中..." : "刷新"}</span>
            </button>
          </div>
        </header>

        {progress && progress.percent < 100 && (
          <div className="progress-banner">
            <RefreshCw size={14} className="spin" color="#07c160" />
            <strong>{progress.phase}</strong>
            <div className="progress-track">
              <div
                className="progress-fill"
                style={{ width: `${progress.percent}%` }}
              />
            </div>
            <span className="num" style={{ color: "var(--text-muted)" }}>
              {progress.percent}% · {progress.detail}
            </span>
          </div>
        )}

        <main className="main-content">
          {activeTab === "dashboard" && (
            <DashboardView
              stats={stats}
              detection={detection}
              settings={settings}
              onDataChanged={handleDataChanged}
              onNavigate={setActiveTab}
              onNotify={notify}
            />
          )}

          {activeTab === "explorer" && (
            <ExplorerView
              refreshSignal={refreshSignal}
              focusSearchSignal={focusSearchSignal}
              onDataChanged={handleDataChanged}
              onNotify={notify}
            />
          )}

          {activeTab === "archive" && (
            <ArchiveView
              settings={settings}
              detection={detection}
              refreshSignal={refreshSignal}
              onDataChanged={handleDataChanged}
              onNotify={notify}
            />
          )}

          {activeTab === "dedup" && (
            <DedupView
              refreshSignal={refreshSignal}
              onDataChanged={handleDataChanged}
              onNotify={notify}
            />
          )}

          {activeTab === "rules" && (
            <RulesView
              onDataChanged={handleDataChanged}
              onNotify={notify}
            />
          )}

          {activeTab === "settings" && (
            <SettingsView
              settings={settings}
              detection={detection}
              onSettingsSaved={(next) => {
                setSettings(next);
                setRefreshSignal((v) => v + 1);
              }}
              onRedetect={refreshOverview}
              onNotify={notify}
            />
          )}
        </main>
      </div>

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        effectiveTheme={effectiveTheme}
        onNavigate={(tab) => {
          setActiveTab(tab);
          if (tab === "explorer") {
            setFocusSearchSignal((v) => v + 1);
          }
        }}
        onScan={handleScan}
        onToggleTheme={handleToggleTheme}
        onNotify={notify}
      />

      {toast && <div className={`toast ${toast.type}`}>{toast.message}</div>}
    </div>
  );
}
