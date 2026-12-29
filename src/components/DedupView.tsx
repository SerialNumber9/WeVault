import { useEffect, useState } from "react";
import {
  CheckCircle2,
  CopyCheck,
  FolderOpen,
  Link2,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  Sparkles,
  Trash2,
} from "lucide-react";
import { api } from "../api";
import type { DedupSummary, FileRecord } from "../types";
import {
  formatBytes,
  formatDateTime,
  getCategoryMeta,
  getLocationBadge,
} from "../utils/format";

interface DedupViewProps {
  refreshSignal: number;
  onDataChanged: () => void;
  onNotify: (msg: string, type?: "info" | "success" | "error") => void;
}

export function DedupView({
  refreshSignal,
  onDataChanged,
  onNotify,
}: DedupViewProps) {
  const [subTab, setSubTab] = useState<"dedup" | "quarantine">("dedup");
  const [scope, setScope] = useState<"all" | "wechat" | "archived">("all");
  const [summary, setSummary] = useState<DedupSummary | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [loading, setLoading] = useState(false);
  const [cleaning, setCleaning] = useState(false);

  const [quarantined, setQuarantined] = useState<FileRecord[]>([]);
  const [qSelectedIds, setQSelectedIds] = useState<Set<number>>(new Set());
  const [qWorking, setQWorking] = useState(false);

  const loadDuplicates = async (targetScope = scope) => {
    setLoading(true);
    try {
      const [res, qList] = await Promise.all([
        api.findDuplicates(targetScope),
        api.listQuarantinedFiles(),
      ]);
      setSummary(res);
      setQuarantined(qList);
      setQSelectedIds(new Set());

      const smart = new Set<number>();
      for (const g of res.groups) {
        for (const item of g.items) {
          if (!item.recommended_keep && !item.already_hardlinked) {
            smart.add(item.file_id);
          }
        }
      }
      setSelectedIds(smart);
    } catch (err) {
      onNotify(`加载去重与隔离区数据失败：${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadDuplicates();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scope, refreshSignal]);

  const handleSmartSelect = () => {
    if (!summary) return;
    const smart = new Set<number>();
    for (const g of summary.groups) {
      for (const item of g.items) {
        if (!item.recommended_keep && !item.already_hardlinked) {
          smart.add(item.file_id);
        }
      }
    }
    setSelectedIds(smart);
  };

  const toggleItem = (groupIndex: number, fileId: number) => {
    if (!summary) return;
    const group = summary.groups[groupIndex];
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(fileId)) {
        next.delete(fileId);
      } else {
        const otherSelectedCount = group.items.filter(
          (i) => i.file_id !== fileId && next.has(i.file_id)
        ).length;
        if (otherSelectedCount >= group.items.length - 1) {
          onNotify("安全保护：每组重复文件必须至少保留 1 份副本", "info");
          return prev;
        }
        next.add(fileId);
      }
      return next;
    });
  };

  const handleCleanup = async (action: "hardlink" | "quarantine" | "trash") => {
    if (selectedIds.size === 0) return;
    setCleaning(true);
    try {
      const res = await api.cleanupDuplicates(Array.from(selectedIds), action);
      const label =
        action === "hardlink"
          ? "硬链接无损去重完成"
          : action === "trash"
            ? "已移入系统回收站"
            : "已移入安全隔离区";
      onNotify(
        `${label}：处理 ${res.processed_count} 个副本，释放 ${formatBytes(res.freed_bytes)}${res.failed_count > 0 ? `（${res.failed_count} 个受保护或跨盘跳过）` : ""}`,
        res.failed_count > 0 && res.processed_count === 0 ? "error" : "success"
      );
      onDataChanged();
      await loadDuplicates();
    } catch (err) {
      onNotify(`去重处理失败：${String(err)}`, "error");
    } finally {
      setCleaning(false);
    }
  };

  const toggleQSelect = (id: number) => {
    setQSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleQSelectAll = () => {
    if (qSelectedIds.size === quarantined.length && quarantined.length > 0) {
      setQSelectedIds(new Set());
    } else {
      setQSelectedIds(new Set(quarantined.map((q) => q.id)));
    }
  };

  const handleRestoreQuarantine = async () => {
    if (qSelectedIds.size === 0) return;
    setQWorking(true);
    try {
      const res = await api.restoreQuarantined(Array.from(qSelectedIds));
      onNotify(
        `已从隔离区还原 ${res.processed_count} 个文件（${formatBytes(res.bytes)}）`,
        res.failed_count > 0 ? "error" : "success"
      );
      onDataChanged();
      await loadDuplicates();
    } catch (err) {
      onNotify(`还原失败：${String(err)}`, "error");
    } finally {
      setQWorking(false);
    }
  };

  const handlePurgeQuarantine = async () => {
    if (qSelectedIds.size === 0) return;
    setQWorking(true);
    try {
      const res = await api.purgeQuarantined(Array.from(qSelectedIds));
      onNotify(
        `已将 ${res.processed_count} 个隔离文件移入系统回收站，彻底释放 ${formatBytes(res.bytes)}`,
        res.failed_count > 0 ? "error" : "success"
      );
      onDataChanged();
      await loadDuplicates();
    } catch (err) {
      onNotify(`清理隔离区失败：${String(err)}`, "error");
    } finally {
      setQWorking(false);
    }
  };

  const selectedBytes =
    summary?.groups
      .flatMap((g) => g.items)
      .filter((i) => selectedIds.has(i.file_id))
      .reduce((acc, i) => acc + i.size_bytes, 0) ?? 0;

  const qTotalBytes = quarantined.reduce((acc, q) => acc + q.size_bytes, 0);

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">三模式内容去重与安全隔离区</h1>
          <p className="page-desc">
            支持 <strong>NTFS/APFS 硬链接无损去重</strong>（释放 100% 重复空间且微信内仍可正常打开转发）、隔离区暂存或移入回收站，内置每组必留 1 份安全锁。
          </p>
        </div>
        <div className="header-actions">
          <div className="segmented">
            <button
              className={subTab === "dedup" ? "active" : ""}
              onClick={() => setSubTab("dedup")}
            >
              内容去重 ({summary?.group_count ?? 0})
            </button>
            <button
              className={subTab === "quarantine" ? "active" : ""}
              onClick={() => setSubTab("quarantine")}
            >
              安全隔离区 ({quarantined.length})
            </button>
          </div>
          <button
            className="btn"
            onClick={() => loadDuplicates()}
            disabled={loading}
          >
            <RefreshCw size={15} className={loading ? "spin" : ""} />
            <span>刷新</span>
          </button>
        </div>
      </div>

      {subTab === "dedup" ? (
        <>
          <div
            className="card"
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              flexWrap: "wrap",
              gap: 12,
            }}
          >
            <div
              style={{
                display: "flex",
                gap: 14,
                alignItems: "center",
                flexWrap: "wrap",
                fontSize: 13,
              }}
            >
              <div className="segmented">
                {[
                  { id: "all", label: "全部联合" },
                  { id: "wechat", label: "仅微信目录" },
                  { id: "archived", label: "仅归档库" },
                ].map((s) => (
                  <button
                    key={s.id}
                    className={scope === s.id ? "active" : ""}
                    onClick={() =>
                      setScope(s.id as "all" | "wechat" | "archived")
                    }
                  >
                    {s.label}
                  </button>
                ))}
              </div>
              <span>
                重复组：<strong>{summary?.group_count ?? 0}</strong>
              </span>
              <span>
                可省空间：
                <strong style={{ color: "var(--accent-text)" }}>
                  {formatBytes(summary?.reclaimable_bytes ?? 0)}
                </strong>
              </span>
              <span>
                已勾选：<strong>{selectedIds.size}</strong> 个（
                {formatBytes(selectedBytes)}）
              </span>
            </div>

            <div className="header-actions">
              <button
                className="btn btn-sm"
                onClick={handleSmartSelect}
                disabled={!summary || summary.group_count === 0}
              >
                <Sparkles size={14} />
                <span>智能勾选</span>
              </button>
              <button
                className="btn btn-primary btn-sm"
                title="同盘 NTFS 硬链接替换：零数据损失释放空间，微信聊天窗口仍可正常打开和转发"
                disabled={cleaning || selectedIds.size === 0}
                onClick={() => handleCleanup("hardlink")}
              >
                <Link2 size={14} />
                <span>硬链接无损去重 ({selectedIds.size})</span>
              </button>
              <button
                className="btn btn-warning btn-sm"
                disabled={cleaning || selectedIds.size === 0}
                onClick={() => handleCleanup("quarantine")}
              >
                <ShieldAlert size={14} />
                <span>移入隔离区</span>
              </button>
              <button
                className="btn btn-danger btn-sm"
                disabled={cleaning || selectedIds.size === 0}
                onClick={() => handleCleanup("trash")}
              >
                <Trash2 size={14} />
                <span>回收站</span>
              </button>
            </div>
          </div>

          {summary && summary.groups.length > 0 ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              {summary.groups.map((group, gIdx) => {
                const cat = getCategoryMeta(group.category);
                return (
                  <div key={group.sha256} className="dup-group">
                    <div className="dup-group-head">
                      <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                        <CopyCheck size={16} color="#8b5cf6" />
                        <span
                          className="badge"
                          style={{ color: cat.color, background: cat.bg }}
                        >
                          {cat.label}
                        </span>
                        <strong className="num">{formatBytes(group.size_bytes)}</strong>
                        <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                          共 {group.items.length} 份一致 · 可省{" "}
                          {formatBytes(group.reclaimable_bytes)}
                        </span>
                      </div>
                      <code style={{ fontSize: 11, color: "var(--text-muted)" }}>
                        SHA-256: {group.sha256.slice(0, 12)}...
                      </code>
                    </div>

                    {group.items.map((item) => {
                      const checked = selectedIds.has(item.file_id);
                      const loc = getLocationBadge(item.location_status);
                      return (
                        <div
                          key={item.file_id}
                          className={`dup-item-row ${!checked ? "keep-row" : ""}`}
                        >
                          <input
                            type="checkbox"
                            checked={checked}
                            disabled={item.already_hardlinked}
                            onChange={() => toggleItem(gIdx, item.file_id)}
                          />
                          <div style={{ flex: 1, minWidth: 0 }}>
                            <div
                              style={{
                                display: "flex",
                                alignItems: "center",
                                gap: 8,
                                flexWrap: "wrap",
                              }}
                            >
                              <span className="file-name-main">{item.file_name}</span>
                              {item.recommended_keep && (
                                <span className="badge badge-wechat">推荐保留</span>
                              )}
                              {item.already_hardlinked && (
                                <span className="badge badge-archived">已硬链接（零额外占用）</span>
                              )}
                              <span className={`badge ${loc.className}`}>{loc.label}</span>
                              <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                                {item.source_label}
                              </span>
                            </div>
                            <div className="file-path-sub" title={item.current_path}>
                              {item.current_path}
                            </div>
                          </div>
                          <div className="num" style={{ fontSize: 12, color: "var(--text-muted)" }}>
                            {formatDateTime(item.modified_at)}
                          </div>
                          <button
                            className="btn btn-ghost btn-sm"
                            title="定位"
                            onClick={() => api.revealInExplorer(item.current_path)}
                          >
                            <FolderOpen size={14} />
                          </button>
                        </div>
                      );
                    })}
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="card">
              <div className="empty-state">
                <CheckCircle2 size={32} color="#10b981" />
                <div>当前范围内没有可释放的重复文件</div>
                <div style={{ fontSize: 12 }}>
                  所有重复副本均已去重或已完成硬链接合并！
                </div>
              </div>
            </div>
          )}
        </>
      ) : (
        <>
          <div
            className="card"
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              flexWrap: "wrap",
              gap: 12,
            }}
          >
            <div style={{ fontSize: 13 }}>
              安全隔离区共有 <strong>{quarantined.length}</strong> 个暂存文件，占用{" "}
              <strong>{formatBytes(qTotalBytes)}</strong>
            </div>
            <div className="header-actions">
              <button
                className="btn btn-sm"
                disabled={qWorking || qSelectedIds.size === 0}
                onClick={handleRestoreQuarantine}
              >
                <RotateCcw size={14} />
                <span>还原已选回原路径 ({qSelectedIds.size})</span>
              </button>
              <button
                className="btn btn-danger btn-sm"
                disabled={qWorking || qSelectedIds.size === 0}
                onClick={handlePurgeQuarantine}
              >
                <Trash2 size={14} />
                <span>移入系统回收站释放空间</span>
              </button>
            </div>
          </div>

          <div className="table-wrap">
            {quarantined.length > 0 ? (
              <table>
                <thead>
                  <tr>
                    <th style={{ width: 38 }}>
                      <input
                        type="checkbox"
                        checked={
                          quarantined.length > 0 &&
                          qSelectedIds.size === quarantined.length
                        }
                        onChange={toggleQSelectAll}
                      />
                    </th>
                    <th>文件名</th>
                    <th>原路径（可一键还原至此）</th>
                    <th>大小</th>
                    <th>时间</th>
                    <th style={{ textAlign: "right" }}>定位</th>
                  </tr>
                </thead>
                <tbody>
                  {quarantined.map((q) => (
                    <tr key={q.id}>
                      <td>
                        <input
                          type="checkbox"
                          checked={qSelectedIds.has(q.id)}
                          onChange={() => toggleQSelect(q.id)}
                        />
                      </td>
                      <td>
                        <span className="file-name-main">{q.file_name}</span>
                      </td>
                      <td>
                        <div className="file-path-sub" style={{ maxWidth: 360 }} title={q.original_path}>
                          {q.original_path}
                        </div>
                      </td>
                      <td className="num">{formatBytes(q.size_bytes)}</td>
                      <td className="num" style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                        {formatDateTime(q.modified_at)}
                      </td>
                      <td style={{ textAlign: "right" }}>
                        <button
                          className="btn btn-ghost btn-sm"
                          onClick={() => api.revealInExplorer(q.current_path)}
                        >
                          <FolderOpen size={14} />
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <div className="empty-state">
                <CheckCircle2 size={30} color="#10b981" />
                <div>安全隔离区为空</div>
                <div style={{ fontSize: 12 }}>
                  去重或归档时移入隔离区的文件会暂存在这里，确认无误后再清理到回收站。
                </div>
              </div>
            )}
          </div>
        </>
      )}
    </>
  );
}
