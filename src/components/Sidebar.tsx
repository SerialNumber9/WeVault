import {
  Archive,
  CopyCheck,
  FolderSearch,
  LayoutDashboard,
  Moon,
  RefreshCw,
  Search,
  Settings,
  ShieldCheck,
  Sparkles,
  Sun,
} from "lucide-react";
import type {
  DashboardStats,
  LiveWatcherStatus,
  NavTab,
  TaskProgress,
} from "../types";
import { formatDateTime } from "../utils/format";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  stats: DashboardStats | null;
  watcherStatus: LiveWatcherStatus | null;
  scanning: boolean;
  progress: TaskProgress | null;
  effectiveTheme: "light" | "dark";
  onToggleTheme: () => void;
  onOpenPalette: () => void;
  onScan: () => void;
}

export function Sidebar({
  activeTab,
  onSelectTab,
  stats,
  watcherStatus,
  scanning,
  progress,
  effectiveTheme,
  onToggleTheme,
  onOpenPalette,
  onScan,
}: SidebarProps) {
  const navItems: {
    id: NavTab;
    label: string;
    icon: typeof LayoutDashboard;
    badge?: number;
    warn?: boolean;
  }[] = [
    { id: "dashboard", label: "总览与体检", icon: LayoutDashboard },
    {
      id: "explorer",
      label: "多维检索",
      icon: FolderSearch,
      badge: stats?.total_files,
    },
    {
      id: "archive",
      label: "超期归档",
      icon: Archive,
      badge: stats?.overdue_files,
      warn: (stats?.overdue_files ?? 0) > 0,
    },
    {
      id: "dedup",
      label: "无损去重",
      icon: CopyCheck,
      badge: (stats?.duplicate_groups ?? 0) + (stats?.quarantined_files ?? 0),
      warn: (stats?.duplicate_groups ?? 0) > 0,
    },
    { id: "rules", label: "智能规则", icon: Sparkles },
    { id: "settings", label: "路径与设置", icon: Settings },
  ];

  return (
    <aside className="sidebar">
      <div className="brand-row">
        <div className="brand">
          <div className="brand-icon">
            <ShieldCheck size={20} />
          </div>
          <div>
            <div className="brand-title">WeVault</div>
            <div className="brand-sub">v2.0 · 微信文件管家</div>
          </div>
        </div>
        <button
          className="btn btn-ghost btn-sm"
          title={effectiveTheme === "dark" ? "切换浅色模式" : "切换深色模式"}
          onClick={onToggleTheme}
        >
          {effectiveTheme === "dark" ? <Sun size={16} /> : <Moon size={16} />}
        </button>
      </div>

      <button className="quick-search-trigger" onClick={onOpenPalette}>
        <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
          <Search size={14} />
          <span>搜文件 / 命令...</span>
        </span>
        <kbd className="palette-kbd">Ctrl K</kbd>
      </button>

      <nav className="nav-list">
        {navItems.map((item) => {
          const Icon = item.icon;
          return (
            <button
              key={item.id}
              className={`nav-item ${activeTab === item.id ? "active" : ""}`}
              onClick={() => onSelectTab(item.id)}
            >
              <span className="nav-item-left">
                <Icon size={17} />
                <span>{item.label}</span>
              </span>
              {item.badge !== undefined && item.badge > 0 && (
                <span className={`nav-badge ${item.warn ? "warn" : ""}`}>
                  {item.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="sidebar-footer">
        <div className="watcher-pill">
          <span
            className={`pulse-dot ${watcherStatus?.active ? "" : "off"}`}
          />
          <span>
            {watcherStatus?.active
              ? `实时监听中 · ${watcherStatus.watched_dirs} 个目录`
              : "实时监听已关闭"}
          </span>
        </div>

        <button
          className="btn btn-primary btn-block"
          onClick={onScan}
          disabled={scanning}
        >
          <RefreshCw size={15} className={scanning ? "spin" : ""} />
          <span>
            {scanning
              ? `扫描中 ${progress?.task === "scan" ? `${progress.percent}%` : "..."}`
              : "扫描并刷新索引"}
          </span>
        </button>
        <div className="scan-meta">
          上次扫描：{formatDateTime(stats?.last_scan_at)}
        </div>
      </div>
    </aside>
  );
}
