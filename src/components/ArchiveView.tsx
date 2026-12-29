import { useEffect, useState } from "react";
import {
  CheckCircle2,
  FolderOpen,
  History,
  Play,
  RefreshCw,
  RotateCcw,
} from "lucide-react";
import { api } from "../api";
import type {
  AppSettings,
  ArchivePreview,
  MigrationBatch,
  WeChatDetectionResult,
} from "../types";
import {
  formatBytes,
  formatDateTime,
  getCategoryMeta,
} from "../utils/format";

interface ArchiveViewProps {
  settings: AppSettings | null;
  detection: WeChatDetectionResult | null;
  refreshSignal: number;
  onDataChanged: () => void;
  onNotify: (msg: string, type?: "info" | "success" | "error") => void;
}

export function ArchiveView({
  settings,
  detection,
  refreshSignal,
  onDataChanged,
  onNotify,
}: ArchiveViewProps) {
  const [overdueDays, setOverdueDays] = useState<number>(
    settings?.overdue_days ?? 30
  );
  const [accountFilter, setAccountFilter] = useState<string>("all");
  const [preview, setPreview] = useState<ArchivePreview | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [batches, setBatches] = useState<MigrationBatch[]>([]);
  const [loading, setLoading] = useState(false);
  const [running, setRunning] = useState(false);
  const [rollingBackId, setRollingBackId] = useState<string | null>(null);

  useEffect(() => {
    if (settings) {
      setOverdueDays(settings.overdue_days);
    }
  }, [settings]);

  const loadPreviewAndHistory = async (days = overdueDays, acc = accountFilter) => {
    setLoading(true);
    try {
      const [p, b] = await Promise.all([
        api.previewArchive(days, acc),
        api.listMigrationBatches(),
      ]);
      setPreview(p);
      setSelectedIds(new Set(p.items.map((i) => i.file_id)));
      setBatches(b);
    } catch (err) {
      onNotify(`加载归档预览失败：${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadPreviewAndHistory();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [overdueDays, accountFilter, refreshSignal]);

  const toggleItem = (id: number) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleAll = () => {
    if (!preview) return;
    if (selectedIds.size === preview.items.length) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(preview.items.map((i) => i.file_id)));
    }
  };

  const handleExecuteArchive = async () => {
    if (!preview || selectedIds.size === 0) return;
    setRunning(true);
    try {
      const ids = Array.from(selectedIds);
      const res = await api.executeArchive(overdueDays, accountFilter, ids);
      const summaryParts = [];
      if (res.moved_count > 0) summaryParts.push(`移出归档 ${res.moved_count} 个`);
      if (res.copied_count > 0) summaryParts.push(`复制归档 ${res.copied_count} 个`);
      if (res.quarantined_duplicate_count > 0)
        summaryParts.push(`重复项移入隔离区 ${res.quarantined_duplicate_count} 个`);
      if (res.skipped_duplicate_count > 0)
        summaryParts.push(`跳过已有重复 ${res.skipped_duplicate_count} 个`);
      if (res.cleaned_empty_dirs > 0)
        summaryParts.push(`清理空月份目录 ${res.cleaned_empty_dirs} 个`);
      if (res.failed_count > 0) summaryParts.push(`失败 ${res.failed_count} 个`);

      onNotify(
        `归档完成：${summaryParts.join("，")}（共处理 ${formatBytes(res.total_bytes_processed)}）`,
        res.failed_count > 0 ? "error" : "success"
      );
      onDataChanged();
      await loadPreviewAndHistory();
    } catch (err) {
      onNotify(`执行归档失败：${String(err)}`, "error");
    } finally {
      setRunning(false);
    }
  };

  const handleRollback = async (batchId: string) => {
    setRollingBackId(batchId);
    try {
      const res = await api.rollbackBatch(batchId);
      onNotify(
        `回滚完成：已还原 ${res.restored_count} 个文件${res.failed_count > 0 ? `，失败 ${res.failed_count} 个` : ""}`,
        res.failed_count > 0 ? "error" : "success"
      );
      onDataChanged();
      await loadPreviewAndHistory();
    } catch (err) {
      onNotify(`回滚失败：${String(err)}`, "error");
    } finally {
      setRollingBackId(null);
    }
  };

  const selectedSize =
    preview?.items
      .filter((i) => selectedIds.has(i.file_id))
      .reduce((acc, i) => acc + i.size_bytes, 0) ?? 0;

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">超期文件自动归档</h1>
          <p className="page-desc">
            将超过指定天数的微信聊天文件按「类型 / 年月」安全移出至独立归档库，自动写入可移植清单并支持一键回滚。
          </p>
        </div>
        <div className="header-actions">
          <button
            className="btn"
            onClick={() => loadPreviewAndHistory()}
            disabled={loading}
          >
            <RefreshCw size={15} className={loading ? "spin" : ""} />
            <span>刷新预览</span>
          </button>
          <button
            className="btn btn-primary"
            disabled={running || selectedIds.size === 0}
            onClick={handleExecuteArchive}
          >
            <Play size={15} />
            <span>
              {running
                ? "正在迁移中..."
                : `${settings?.move_mode === "copy" ? "复制归档" : "移出并归档"}已选 (${selectedIds.size})`}
            </span>
          </button>
        </div>
      </div>

      <div className="card" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="filter-bar" style={{ justifyContent: "space-between" }}>
          <div className="filter-bar">
            <span style={{ fontSize: 13, fontWeight: 600 }}>超期阈值：</span>
            <div className="segmented">
              {[0, 7, 30, 90, 180].map((d) => (
                <button
                  key={d}
                  className={overdueDays === d ? "active" : ""}
                  onClick={() => setOverdueDays(d)}
                >
                  {d === 0 ? "全部" : `${d} 天前`}
                </button>
              ))}
            </div>
            <input
              type="number"
              min={0}
              max={3650}
              className="input"
              style={{ width: 84 }}
              value={overdueDays}
              onChange={(e) => setOverdueDays(Math.max(0, Number(e.target.value) || 0))}
            />
            <span style={{ fontSize: 12.5, color: "var(--text-muted)" }}>天前</span>

            <select
              className="select"
              value={accountFilter}
              onChange={(e) => setAccountFilter(e.target.value)}
            >
              <option value="all">全部微信账号</option>
              {detection?.accounts.map((acc) => (
                <option key={acc.account_id} value={acc.account_id}>
                  {acc.display_name}
                </option>
              ))}
            </select>
          </div>

          <div style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>
            模式：
            <strong>
              {settings?.move_mode === "copy" ? "仅复制保留原文件" : "安全移出微信目录"}
            </strong>
            {" · "}目标：<code>{preview?.target_root || settings?.archive_root}</code>
          </div>
        </div>

        <div
          style={{
            display: "flex",
            gap: 20,
            flexWrap: "wrap",
            padding: "10px 14px",
            background: "var(--bg-subtle)",
            borderRadius: 10,
            fontSize: 13,
          }}
        >
          <span>
            待迁移候选：<strong>{preview?.total_candidates ?? 0}</strong> 个（
            {formatBytes(preview?.total_size ?? 0)}）
          </span>
          <span>
            已勾选：<strong>{selectedIds.size}</strong> 个（{formatBytes(selectedSize)}）
          </span>
          <span style={{ color: "var(--warning)" }}>
            归档库已有重复：<strong>{preview?.duplicate_count ?? 0}</strong> 个（
            {formatBytes(preview?.duplicate_size ?? 0)}）
          </span>
          {preview && preview.duplicate_count > 0 && (
            <button
              className="btn btn-sm"
              style={{ marginLeft: "auto" }}
              onClick={() =>
                setSelectedIds(
                  new Set(
                    preview.items
                      .filter((i) => !i.is_duplicate_in_archive)
                      .map((i) => i.file_id)
                  )
                )
              }
            >
              仅勾选非重复项 ({preview.total_candidates - preview.duplicate_count})
            </button>
          )}
        </div>
      </div>

      <div className="table-wrap">
        {preview && preview.items.length > 0 ? (
          <table>
            <thead>
              <tr>
                <th style={{ width: 38 }}>
                  <input
                    type="checkbox"
                    checked={
                      preview.items.length > 0 &&
                      selectedIds.size === preview.items.length
                    }
                    onChange={toggleAll}
                  />
                </th>
                <th>文件名</th>
                <th>类型</th>
                <th>来源</th>
                <th>预计归档目标路径</th>
                <th>大小</th>
                <th>时间</th>
              </tr>
            </thead>
            <tbody>
              {preview.items.map((item) => {
                const cat = getCategoryMeta(item.category);
                return (
                  <tr key={item.file_id}>
                    <td>
                      <input
                        type="checkbox"
                        checked={selectedIds.has(item.file_id)}
                        onChange={() => toggleItem(item.file_id)}
                      />
                    </td>
                    <td>
                      <div className="file-name-cell" style={{ maxWidth: 240 }}>
                        <span className="file-name-main" title={item.file_name}>
                          {item.file_name}
                        </span>
                        {item.is_duplicate_in_archive && (
                          <span className="badge badge-dup" style={{ width: "fit-content" }}>
                            归档库已有同内容副本
                          </span>
                        )}
                      </div>
                    </td>
                    <td>
                      <span
                        className="badge"
                        style={{ color: cat.color, background: cat.bg }}
                      >
                        {cat.label}
                      </span>
                    </td>
                    <td style={{ fontSize: 12.5 }}>{item.source_label}</td>
                    <td>
                      <div className="file-path-sub" style={{ maxWidth: 320 }} title={item.dst_path}>
                        {item.dst_path}
                      </div>
                    </td>
                    <td className="num">{formatBytes(item.size_bytes)}</td>
                    <td className="num" style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>
                      {formatDateTime(item.modified_at)}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        ) : (
          <div className="empty-state">
            <CheckCircle2 size={30} color="#10b981" />
            <div>当前没有超过 {overdueDays} 天未归档的微信文件</div>
            <div style={{ fontSize: 12 }}>
              你可以调小超期天数，或者点击左侧「扫描并刷新索引」更新列表。
            </div>
          </div>
        )}
      </div>

      <div className="card">
        <div className="card-header">
          <h2 className="card-title">
            <History size={16} />
            <span>迁移历史与一键回滚</span>
          </h2>
          {settings?.archive_root && (
            <button
              className="btn btn-sm"
              onClick={() => api.revealInExplorer(settings.archive_root)}
            >
              <FolderOpen size={14} />
              <span>打开归档根目录</span>
            </button>
          )}
        </div>

        {batches.length > 0 ? (
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>执行时间</th>
                  <th>触发 / 规则</th>
                  <th>归档数量</th>
                  <th>跳过重复</th>
                  <th>处理体积</th>
                  <th>状态</th>
                  <th style={{ textAlign: "right" }}>操作</th>
                </tr>
              </thead>
              <tbody>
                {batches.map((b) => (
                  <tr key={b.batch_id}>
                    <td className="num">{formatDateTime(b.created_at)}</td>
                    <td>
                      <span
                        className={`badge ${b.trigger_source === "auto" ? "badge-archived" : "badge-neutral"}`}
                        style={{ marginRight: 6 }}
                      >
                        {b.trigger_source === "auto" ? "定时自动" : "手动"}
                      </span>
                      {b.mode === "copy" ? "复制" : "移出"} · &gt;{b.overdue_days}天
                    </td>
                    <td className="num">{b.moved_count}</td>
                    <td className="num">{b.skipped_duplicate_count}</td>
                    <td className="num">{formatBytes(b.total_bytes)}</td>
                    <td>
                      <span
                        className={`badge ${
                          b.status === "rolled_back"
                            ? "badge-neutral"
                            : b.status === "completed"
                              ? "badge-wechat"
                              : "badge-quarantine"
                        }`}
                      >
                        {b.status === "completed"
                          ? "已完成"
                          : b.status === "rolled_back"
                            ? "已回滚"
                            : "部分完成"}
                      </span>
                    </td>
                    <td style={{ textAlign: "right" }}>
                      {b.status !== "rolled_back" && b.moved_count > 0 && (
                        <button
                          className="btn btn-sm"
                          disabled={rollingBackId === b.batch_id}
                          onClick={() => handleRollback(b.batch_id)}
                        >
                          <RotateCcw size={13} />
                          <span>
                            {rollingBackId === b.batch_id ? "回滚中..." : "一键还原"}
                          </span>
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div style={{ fontSize: 13, color: "var(--text-muted)", padding: "8px 0" }}>
            暂无迁移历史记录。每次归档都会生成完整批次日志，随时可以一键还原。
          </div>
        )}
      </div>
    </>
  );
}
