import { useEffect, useState } from "react";
import {
  Archive,
  ArrowRight,
  Clock,
  CopyCheck,
  ExternalLink,
  Flame,
  FolderOpen,
  HardDrive,
  RefreshCw,
  Search,
  ShieldCheck,
  Trash2,
  TrendingUp,
} from "lucide-react";
import { api } from "../api";
import type {
  AppSettings,
  CacheFolderItem,
  DashboardStats,
  NavTab,
  WeChatDetectionResult,
} from "../types";
import { formatBytes, formatDateTime, getCategoryMeta } from "../utils/format";

interface DashboardViewProps {
  stats: DashboardStats | null;
  detection: WeChatDetectionResult | null;
  settings: AppSettings | null;
  scanning: boolean;
  onScan: () => void;
  onDataChanged: () => void;
  onNavigate: (tab: NavTab) => void;
  onNotify: (msg: string, type?: "info" | "success" | "error") => void;
}

export function DashboardView({
  stats,
  detection,
  settings,
  scanning,
  onScan,
  onDataChanged,
  onNavigate,
  onNotify,
}: DashboardViewProps) {
  const [caches, setCaches] = useState<CacheFolderItem[]>([]);
  const [cacheScanning, setCacheScanning] = useState(false);
  const [cleaningCache, setCleaningCache] = useState(false);

  const loadCaches = async () => {
    setCacheScanning(true);
    try {
      const list = await api.scanWechatCaches();
      setCaches(list);
    } catch {
      setCaches([]);
    } finally {
      setCacheScanning(false);
    }
  };

  useEffect(() => {
    loadCaches();
  }, [detection]);

  const handleCleanCaches = async (targetPaths: string[]) => {
    if (targetPaths.length === 0) return;
    setCleaningCache(true);
    try {
      const res = await api.cleanWechatCaches(targetPaths);
      onNotify(
        `安全缓存瘦身完成：已移入回收站 ${res.cleaned_files} 个缓存文件，释放 ${formatBytes(res.freed_bytes)}`,
        res.failed_count > 0 ? "info" : "success"
      );
      await loadCaches();
    } catch (err) {
      onNotify(`缓存清理失败：${String(err)}`, "error");
    } finally {
      setCleaningCache(false);
    }
  };

  const handleArchiveSingle = async (fileId: number, fileName: string) => {
    try {
      const res = await api.executeArchive(undefined, undefined, [fileId]);
      if (res.failed_count > 0) {
        onNotify(res.errors[0] || "归档失败", "error");
      } else {
        onNotify(`已移出归档大文件「${fileName}」`, "success");
        onDataChanged();
      }
    } catch (err) {
      onNotify(`归档失败：${String(err)}`, "error");
    }
  };

  const maxCategorySize = Math.max(
    ...(stats?.categories.map((c) => c.total_size) ?? [1]),
    1
  );

  const trend = stats?.monthly_trend ?? [];
  const maxMonthBytes = Math.max(
    ...trend.map((m) => m.wechat_bytes + m.archived_bytes),
    1
  );

  // Storage Health Ring math
  const totalBytes = Math.max(stats?.total_size ?? 0, 1);
  const archivedPct = Math.round(((stats?.archived_size ?? 0) / totalBytes) * 100);
  const overduePct = Math.round(((stats?.overdue_size ?? 0) / totalBytes) * 100);
  const activeWechatBytes = Math.max(
    (stats?.wechat_size ?? 0) - (stats?.overdue_size ?? 0),
    0
  );
  const circumference = 2 * Math.PI * 52;
  const archivedArc = ((stats?.archived_size ?? 0) / totalBytes) * circumference;
  const overdueArc = ((stats?.overdue_size ?? 0) / totalBytes) * circumference;
  const activeArc = (activeWechatBytes / totalBytes) * circumference;

  const totalCacheBytes = caches.reduce((sum, c) => sum + c.size_bytes, 0);

  const handleOpenPath = async (p: string) => {
    try {
      await api.revealInExplorer(p);
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const scheduleLabel = () => {
    switch (settings?.auto_archive_schedule) {
      case "every_6h":
        return "每 6 小时自动归档";
      case "daily":
        return `每天 ${String(settings.auto_archive_hour).padStart(2, "0")}:00 自动归档`;
      case "weekly":
        return `每周定时 ${String(settings.auto_archive_hour).padStart(2, "0")}:00`;
      default:
        return "定时归档未开启";
    }
  };

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">空间体检与文件总览</h1>
          <p className="page-desc">
            统一管理微信 4.x / 3.x / 企业微信聊天文件，自动归档超期大文件、硬链接无损去重与安全缓存瘦身。
          </p>
        </div>
        <div className="header-actions">
          <span
            className={`badge ${
              settings?.auto_archive_schedule &&
              settings.auto_archive_schedule !== "off"
                ? "badge-wechat"
                : "badge-neutral"
            }`}
            style={{ padding: "5px 10px", cursor: "pointer" }}
            onClick={() => onNavigate("settings")}
          >
            <Clock size={12} />
            <span>{scheduleLabel()}</span>
          </span>
          <button className="btn" onClick={onScan} disabled={scanning}>
            <RefreshCw size={15} className={scanning ? "spin" : ""} />
            <span>{scanning ? "扫描中..." : "立即扫描"}</span>
          </button>
          <button
            className="btn btn-primary"
            onClick={() => onNavigate("archive")}
          >
            <Archive size={15} />
            <span>执行超期归档</span>
            <ArrowRight size={14} />
          </button>
        </div>
      </div>

      {/* 4 Primary KPI Cards */}
      <div className="stats-grid">
        <div className="stat-card" onClick={() => onNavigate("explorer")}>
          <div className="stat-top">
            <span>微信原目录文件</span>
            <HardDrive size={16} color="#059669" />
          </div>
          <div className="stat-value">{stats?.wechat_files ?? 0}</div>
          <div className="stat-sub">
            占用 {formatBytes(stats?.wechat_size ?? 0)}
          </div>
        </div>

        <div className="stat-card" onClick={() => onNavigate("archive")}>
          <div className="stat-top">
            <span>超期待移出（&gt;{settings?.overdue_days ?? 30}天）</span>
            <Archive size={16} color="#d97706" />
          </div>
          <div className="stat-value" style={{ color: "var(--warning)" }}>
            {stats?.overdue_files ?? 0}
          </div>
          <div className="stat-sub">
            可释放微信空间 {formatBytes(stats?.overdue_size ?? 0)}
          </div>
        </div>

        <div className="stat-card" onClick={() => onNavigate("explorer")}>
          <div className="stat-top">
            <span>已归档文件库</span>
            <Search size={16} color="#2563eb" />
          </div>
          <div className="stat-value" style={{ color: "var(--info)" }}>
            {stats?.archived_files ?? 0}
          </div>
          <div className="stat-sub">
            {formatBytes(stats?.archived_size ?? 0)} · 全文索引{" "}
            {stats?.content_indexed_files ?? 0} 篇
          </div>
        </div>

        <div className="stat-card" onClick={() => onNavigate("dedup")}>
          <div className="stat-top">
            <span>可无损去重空间</span>
            <CopyCheck size={16} color="#8b5cf6" />
          </div>
          <div className="stat-value" style={{ color: "#8b5cf6" }}>
            {formatBytes(stats?.duplicate_reclaimable_size ?? 0)}
          </div>
          <div className="stat-sub">
            {stats?.duplicate_groups ?? 0} 组重复文件
            {(stats?.quarantined_files ?? 0) > 0
              ? ` · 隔离区 ${stats?.quarantined_files} 项`
              : ""}
          </div>
        </div>
      </div>

      {/* Space Health Ring + Monthly Trend */}
      <div className="two-col">
        <div className="card">
          <div className="card-header">
            <h2 className="card-title">
              <TrendingUp size={16} color="#059669" />
              <span>月度文件体积趋势</span>
            </h2>
            <div style={{ display: "flex", gap: 12, fontSize: 12, color: "var(--text-muted)" }}>
              <span>
                <span className="legend-dot" style={{ background: "#10b981" }} />
                微信内
              </span>
              <span>
                <span className="legend-dot" style={{ background: "#3b82f6" }} />
                已归档
              </span>
            </div>
          </div>

          {trend.length > 0 ? (
            <div
              style={{
                display: "grid",
                gridTemplateColumns: `repeat(${trend.length}, minmax(36px, 1fr))`,
                gap: 8,
                alignItems: "end",
                height: 152,
                paddingTop: 12,
              }}
            >
              {trend.map((m) => {
                const total = m.wechat_bytes + m.archived_bytes;
                const wechatH = Math.round((m.wechat_bytes / maxMonthBytes) * 102);
                const archH = Math.round((m.archived_bytes / maxMonthBytes) * 102);
                return (
                  <div
                    key={m.month}
                    title={`${m.month}（${m.file_count} 个文件）\n微信原目录：${formatBytes(m.wechat_bytes)}\n已归档库：${formatBytes(m.archived_bytes)}`}
                    style={{
                      display: "flex",
                      flexDirection: "column",
                      alignItems: "center",
                      gap: 5,
                      height: "100%",
                      justifyContent: "flex-end",
                    }}
                  >
                    <span
                      className="num"
                      style={{ fontSize: 10, color: "var(--text-muted)" }}
                    >
                      {formatBytes(total)}
                    </span>
                    <div
                      style={{
                        width: "72%",
                        maxWidth: 30,
                        display: "flex",
                        flexDirection: "column",
                        justifyContent: "flex-end",
                        borderRadius: 6,
                        overflow: "hidden",
                        minHeight: 4,
                        background: "var(--bg-subtle)",
                      }}
                    >
                      {archH > 0 && (
                        <div style={{ height: Math.max(3, archH), background: "#3b82f6" }} />
                      )}
                      {wechatH > 0 && (
                        <div style={{ height: Math.max(3, wechatH), background: "#10b981" }} />
                      )}
                    </div>
                    <span className="num" style={{ fontSize: 10.5, color: "var(--text-secondary)" }}>
                      {m.month.slice(2)}
                    </span>
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="empty-state" style={{ padding: "30px 10px" }}>
              点击「立即扫描」生成月度存储趋势图
            </div>
          )}
        </div>

        <div className="card">
          <div className="card-header">
            <h2 className="card-title">
              <ShieldCheck size={16} color="#059669" />
              <span>存储健康度分布</span>
            </h2>
            <span className="num" style={{ fontSize: 12, color: "var(--text-muted)" }}>
              管理总计 {formatBytes(stats?.total_size ?? 0)}
            </span>
          </div>

          <div className="ring-layout">
            <svg width="132" height="132" viewBox="0 0 132 132">
              <circle
                cx="66"
                cy="66"
                r="52"
                fill="none"
                stroke="var(--bg-subtle)"
                strokeWidth="13"
              />
              <circle
                cx="66"
                cy="66"
                r="52"
                fill="none"
                stroke="#3b82f6"
                strokeWidth="13"
                strokeDasharray={`${archivedArc} ${circumference}`}
                transform="rotate(-90 66 66)"
              />
              <circle
                cx="66"
                cy="66"
                r="52"
                fill="none"
                stroke="#f59e0b"
                strokeWidth="13"
                strokeDasharray={`${overdueArc} ${circumference}`}
                strokeDashoffset={-archivedArc}
                transform="rotate(-90 66 66)"
              />
              <circle
                cx="66"
                cy="66"
                r="52"
                fill="none"
                stroke="#10b981"
                strokeWidth="13"
                strokeDasharray={`${activeArc} ${circumference}`}
                strokeDashoffset={-(archivedArc + overdueArc)}
                transform="rotate(-90 66 66)"
              />
              <text
                x="66"
                y="62"
                textAnchor="middle"
                fill="var(--text-primary)"
                fontSize="18"
                fontWeight="700"
              >
                {archivedPct}%
              </text>
              <text
                x="66"
                y="80"
                textAnchor="middle"
                fill="var(--text-muted)"
                fontSize="11"
              >
                已归档占比
              </text>
            </svg>

            <div className="ring-legend">
              <div className="ring-legend-row">
                <span>
                  <span className="legend-dot" style={{ background: "#3b82f6" }} />
                  已归档文件库
                </span>
                <strong className="num">{formatBytes(stats?.archived_size ?? 0)}</strong>
              </div>
              <div className="ring-legend-row">
                <span>
                  <span className="legend-dot" style={{ background: "#f59e0b" }} />
                  超期待移出 ({overduePct}%)
                </span>
                <strong className="num">{formatBytes(stats?.overdue_size ?? 0)}</strong>
              </div>
              <div className="ring-legend-row">
                <span>
                  <span className="legend-dot" style={{ background: "#10b981" }} />
                  近期活跃微信文件
                </span>
                <strong className="num">{formatBytes(activeWechatBytes)}</strong>
              </div>
              <div className="ring-legend-row">
                <span>
                  <span className="legend-dot" style={{ background: "#8b5cf6" }} />
                  重复文件可释放
                </span>
                <strong className="num" style={{ color: "var(--accent-text)" }}>
                  {formatBytes(stats?.duplicate_reclaimable_size ?? 0)}
                </strong>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Big Files Hunter + Safe Cache Cleaner */}
      <div className="two-col">
        <div className="card">
          <div className="card-header">
            <h2 className="card-title">
              <Flame size={16} color="#ea580c" />
              <span>大文件猎手（Top 8 空间大户）</span>
            </h2>
            <button
              className="btn btn-sm"
              onClick={() => onNavigate("explorer")}
            >
              全部文件
            </button>
          </div>

          {stats && stats.top_largest_files.length > 0 ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              {stats.top_largest_files.slice(0, 6).map((f) => {
                const cat = getCategoryMeta(f.category);
                return (
                  <div key={f.id} className="big-file-row">
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <div style={{ display: "flex", alignItems: "center", gap: 7 }}>
                        <span
                          className="badge"
                          style={{ color: cat.color, background: cat.bg }}
                        >
                          {cat.label}
                        </span>
                        <span className="file-name-main" title={f.file_name}>
                          {f.file_name}
                        </span>
                      </div>
                      <div className="file-path-sub" style={{ marginTop: 2 }}>
                        {f.source_label} · {formatDateTime(f.modified_at)}
                      </div>
                    </div>
                    <strong className="num" style={{ fontSize: 13 }}>
                      {formatBytes(f.size_bytes)}
                    </strong>
                    <div style={{ display: "flex", gap: 2 }}>
                      <button
                        className="btn btn-ghost btn-sm"
                        title="打开"
                        onClick={() => api.openFile(f.current_path)}
                      >
                        <ExternalLink size={13} />
                      </button>
                      <button
                        className="btn btn-ghost btn-sm"
                        title="定位"
                        onClick={() => handleOpenPath(f.current_path)}
                      >
                        <FolderOpen size={13} />
                      </button>
                      {f.location_status === "wechat" && (
                        <button
                          className="btn btn-ghost btn-sm"
                          title="立即移出归档"
                          onClick={() => handleArchiveSingle(f.id, f.file_name)}
                        >
                          <Archive size={13} color="#059669" />
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="empty-state" style={{ padding: "26px 12px" }}>
              暂无大文件数据
            </div>
          )}
        </div>

        <div className="card">
          <div className="card-header">
            <h2 className="card-title">
              <Trash2 size={16} color="#059669" />
              <span>微信安全缓存瘦身</span>
            </h2>
            <div style={{ display: "flex", gap: 6 }}>
              <button
                className="btn btn-sm"
                onClick={loadCaches}
                disabled={cacheScanning}
              >
                <RefreshCw size={13} className={cacheScanning ? "spin" : ""} />
              </button>
              {caches.length > 0 && (
                <button
                  className="btn btn-primary btn-sm"
                  disabled={cleaningCache}
                  onClick={() => handleCleanCaches(caches.map((c) => c.path))}
                >
                  <span>
                    {cleaningCache
                      ? "清理中..."
                      : `一键释放 ${formatBytes(totalCacheBytes)}`}
                  </span>
                </button>
              )}
            </div>
          </div>

          <div
            style={{
              fontSize: 12,
              color: "var(--text-muted)",
              marginBottom: 10,
            }}
          >
            仅扫描朋友圈/运行临时缓存，移入系统回收站，<strong>绝不触碰聊天记录、数据库与重要文件</strong>。
          </div>

          {caches.length > 0 ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              {caches.map((c) => (
                <div key={c.id} className="big-file-row">
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                      <strong style={{ fontSize: 13 }}>{c.category_label}</strong>
                      <span className="badge badge-neutral">{c.account_name}</span>
                    </div>
                    <div className="file-path-sub" title={c.safety_note}>
                      {c.file_count} 个缓存文件 · {c.safety_note}
                    </div>
                  </div>
                  <strong className="num" style={{ color: "var(--warning)" }}>
                    {formatBytes(c.size_bytes)}
                  </strong>
                  <button
                    className="btn btn-sm"
                    disabled={cleaningCache}
                    onClick={() => handleCleanCaches([c.path])}
                  >
                    清理
                  </button>
                </div>
              ))}
            </div>
          ) : (
            <div className="empty-state" style={{ padding: "26px 12px" }}>
              <div>当前未发现冗余微信缓存</div>
              <div style={{ fontSize: 12 }}>你的微信缓存非常干净！</div>
            </div>
          )}
        </div>
      </div>

      {/* Detected Accounts + Category Distribution */}
      <div className="two-col">
        <div className="card">
          <div className="card-header">
            <h2 className="card-title">自动识别到的微信 / 企业微信账号</h2>
            <button className="btn btn-sm" onClick={() => onNavigate("settings")}>
              管理路径
            </button>
          </div>

          {detection && detection.accounts.length > 0 ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
              {detection.accounts.map((acc) => (
                <div key={acc.root_path} className="account-item">
                  <div className="account-top">
                    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      <strong>{acc.display_name}</strong>
                      <span
                        className={`badge ${
                          acc.version === "wecom" ? "badge-wecom" : "badge-wechat"
                        }`}
                      >
                        {acc.version === "wecom"
                          ? "企业微信"
                          : `微信 ${acc.version}`}
                      </span>
                    </div>
                    <button
                      className="btn btn-ghost btn-sm"
                      onClick={() => handleOpenPath(acc.root_path)}
                    >
                      <FolderOpen size={14} />
                      <span>打开目录</span>
                    </button>
                  </div>
                  <div className="file-path-sub" title={acc.root_path}>
                    {acc.root_path}
                  </div>
                  <div
                    style={{
                      display: "flex",
                      gap: 16,
                      fontSize: 12,
                      color: "var(--text-secondary)",
                    }}
                  >
                    <span>聊天文件：{acc.file_count} 个</span>
                    <span>视频：{acc.video_count} 个</span>
                    <span>合计：{formatBytes(acc.total_size)}</span>
                  </div>
                </div>
              ))}
            </div>
          ) : (
            <div className="empty-state">
              <div>暂未自动识别到微信文件目录</div>
              <button
                className="btn btn-primary btn-sm"
                onClick={() => onNavigate("settings")}
              >
                前往手动配置
              </button>
            </div>
          )}
        </div>

        <div className="card">
          <div className="card-header">
            <h2 className="card-title">文件类型空间分布</h2>
            <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
              共 {stats?.total_files ?? 0} 个 · {formatBytes(stats?.total_size ?? 0)}
            </span>
          </div>

          {stats && stats.categories.length > 0 ? (
            <div className="cat-list">
              {stats.categories.map((cat) => {
                const meta = getCategoryMeta(cat.category);
                const pct = Math.max(
                  3,
                  Math.round((cat.total_size / maxCategorySize) * 100)
                );
                return (
                  <div key={cat.category} className="cat-row">
                    <div className="cat-row-top">
                      <span style={{ fontWeight: 500 }}>
                        {cat.label}{" "}
                        <span style={{ color: "var(--text-muted)", fontWeight: 400 }}>
                          ({cat.count})
                        </span>
                      </span>
                      <span className="num" style={{ color: "var(--text-secondary)" }}>
                        {formatBytes(cat.total_size)}
                      </span>
                    </div>
                    <div className="cat-bar-bg">
                      <div
                        className="cat-bar-fill"
                        style={{ width: `${pct}%`, background: meta.color }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="empty-state" style={{ padding: "26px 12px" }}>
              暂无分类数据
            </div>
          )}
        </div>
      </div>
    </>
  );
}
