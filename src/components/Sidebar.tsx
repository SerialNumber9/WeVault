import {
  Archive,
  CopyCheck,
  FolderSearch,
  LayoutDashboard,
  Moon,
  RefreshCw,
  Settings,
  ShieldCheck,
  Sparkles,
  Sun,
} from "lucide-react";
import type { DashboardStats, NavTab } from "../types";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  stats: DashboardStats | null;
  scanning: boolean;
  effectiveTheme: "light" | "dark";
  onToggleTheme: () => void;
  onScan: () => void;
}

function formatRailBadge(n: number | undefined): string | null {
  if (!n || n <= 0) return null;
  return n > 99 ? "99+" : String(n);
}

export function Sidebar({
  activeTab,
  onSelectTab,
  stats,
  scanning,
  effectiveTheme,
  onToggleTheme,
  onScan,
}: SidebarProps) {
  const navItems: {
    id: NavTab;
    label: string;
    icon: typeof LayoutDashboard;
    badge?: number;
    redDot?: boolean;
  }[] = [
    { id: "dashboard", label: "总览", icon: LayoutDashboard },
    { id: "explorer", label: "检索", icon: FolderSearch },
    {
      id: "archive",
      label: "归档",
      icon: Archive,
      badge: stats?.overdue_files,
      redDot: true,
    },
    {
      id: "dedup",
      label: "去重",
      icon: CopyCheck,
      badge: stats?.duplicate_groups,
      redDot: true,
    },
    { id: "rules", label: "规则", icon: Sparkles },
  ];

  return (
    <aside className="wx-rail" aria-label="主导航栏">
      <div
        className="wx-avatar"
        title="WeVault · 微信文件归档管家 v2.1"
        onClick={() => onSelectTab("dashboard")}
      >
        <ShieldCheck size={21} />
      </div>

      <nav className="wx-rail-nav">
        {navItems.map((item) => {
          const Icon = item.icon;
          const badgeText = formatRailBadge(item.badge);
          return (
            <button
              key={item.id}
              className={`wx-rail-btn ${activeTab === item.id ? "active" : ""}`}
              title={item.label}
              onClick={() => onSelectTab(item.id)}
            >
              <Icon size={20} strokeWidth={1.85} />
              <span className="wx-rail-label">{item.label}</span>
              {badgeText && (
                <span
                  className={`wx-rail-badge ${item.redDot ? "" : "subtle"}`}
                >
                  {badgeText}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="wx-rail-footer">
        <button
          className="wx-rail-icon-btn"
          title={scanning ? "正在扫描索引..." : "立即扫描并刷新索引 (F5)"}
          disabled={scanning}
          onClick={onScan}
        >
          <RefreshCw size={18} className={scanning ? "spin" : ""} />
        </button>

        <button
          className="wx-rail-icon-btn"
          title={effectiveTheme === "dark" ? "切换浅色模式" : "切换深色模式"}
          onClick={onToggleTheme}
        >
          {effectiveTheme === "dark" ? <Sun size={18} /> : <Moon size={18} />}
        </button>

        <button
          className={`wx-rail-icon-btn ${activeTab === "settings" ? "active" : ""}`}
          title="存储路径与设置"
          onClick={() => onSelectTab("settings")}
        >
          <Settings size={18} />
        </button>
      </div>
    </aside>
  );
}
