import { useEffect, useRef, useState } from "react";
import {
  Archive,
  ChevronLeft,
  ChevronRight,
  CopyCheck,
  Download,
  ExternalLink,
  Eye,
  FileText,
  FolderOpen,
  RotateCcw,
  Search,
  Tag,
  X,
} from "lucide-react";
import { api } from "../api";
import type {
  FilePreviewData,
  FileRecord,
  SearchFilter,
  SearchResult,
  SourceFacets,
} from "../types";
import {
  CATEGORY_META,
  formatBytes,
  formatDateTime,
  getCategoryMeta,
  getLocationBadge,
} from "../utils/format";

interface ExplorerViewProps {
  refreshSignal: number;
  focusSearchSignal: number;
  onDataChanged: () => void;
  onNotify: (msg: string, type?: "info" | "success" | "error") => void;
}

const PAGE_SIZE = 80;

export function ExplorerView({
  refreshSignal,
  focusSearchSignal,
  onDataChanged,
  onNotify,
}: ExplorerViewProps) {
  const searchInputRef = useRef<HTMLInputElement>(null);

  const [query, setQuery] = useState("");
  const [searchContent, setSearchContent] = useState(true);
  const [locationStatus, setLocationStatus] = useState("all");
  const [category, setCategory] = useState("all");
  const [sourceAccount, setSourceAccount] = useState("all");
  const [sourceChannel, setSourceChannel] = useState("all");
  const [sourceLabelFilter, setSourceLabelFilter] = useState("all");
  const [tagFilter, setTagFilter] = useState("all");
  const [timePreset, setTimePreset] = useState("all");
  const [customFrom, setCustomFrom] = useState("");
  const [customTo, setCustomTo] = useState("");
  const [sortBy, setSortBy] = useState<"modified_at" | "size_bytes" | "file_name">(
    "modified_at"
  );
  const [sortDir, setSortDir] = useState<"desc" | "asc">("desc");
  const [page, setPage] = useState(0);

  const [facets, setFacets] = useState<SourceFacets>({
    accounts: [],
    labels: [],
    tags: [],
  });
  const [result, setResult] = useState<SearchResult>({
    items: [],
    total: 0,
    total_size: 0,
  });
  const [loading, setLoading] = useState(false);

  // Selection & batch edit
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [showBatchModal, setShowBatchModal] = useState(false);
  const [batchSourceLabel, setBatchSourceLabel] = useState("");
  const [batchAddTags, setBatchAddTags] = useState("");

  // Inspector drawer
  const [inspectedFile, setInspectedFile] = useState<FileRecord | null>(null);
  const [previewData, setPreviewData] = useState<FilePreviewData | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);

  // Single metadata edit modal
  const [editingFile, setEditingFile] = useState<FileRecord | null>(null);
  const [editSourceLabel, setEditSourceLabel] = useState("");
  const [editTagsInput, setEditTagsInput] = useState("");

  useEffect(() => {
    if (focusSearchSignal > 0) {
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
    }
  }, [focusSearchSignal]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setInspectedFile(null);
        setEditingFile(null);
        setShowBatchModal(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const buildFilter = (overrideOffset?: number): SearchFilter => {
    const now = Math.floor(Date.now() / 1000);
    let time_from: number | undefined;
    let time_to: number | undefined;

    if (timePreset === "last7") {
      time_from = now - 7 * 86400;
    } else if (timePreset === "last30") {
      time_from = now - 30 * 86400;
    } else if (timePreset === "older30") {
      time_to = now - 30 * 86400;
    } else if (timePreset === "older90") {
      time_to = now - 90 * 86400;
    } else if (timePreset === "custom") {
      if (customFrom) {
        time_from = Math.floor(new Date(`${customFrom}T00:00:00`).getTime() / 1000);
      }
      if (customTo) {
        time_to = Math.floor(new Date(`${customTo}T23:59:59`).getTime() / 1000);
      }
    }

    return {
      query: query.trim() || undefined,
      search_content: searchContent,
      location_status: locationStatus,
      category,
      source_account: sourceAccount,
      source_channel: sourceChannel,
      source_label: sourceLabelFilter,
      tag: tagFilter,
      time_from,
      time_to,
      sort_by: sortBy,
      sort_dir: sortDir,
      limit: PAGE_SIZE,
      offset: overrideOffset ?? page * PAGE_SIZE,
    };
  };

  const loadFacets = async () => {
    try {
      const f = await api.getSourceFacets();
      setFacets(f);
    } catch {
      // ignore initial empty state
    }
  };

  const runSearch = async (targetPage = page) => {
    setLoading(true);
    try {
      const res = await api.searchFiles(buildFilter(targetPage * PAGE_SIZE));
      setResult(res);
    } catch (err) {
      onNotify(`检索失败：${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadFacets();
  }, [refreshSignal]);

  // Reset to page 0 when filters change
  useEffect(() => {
    setPage(0);
    setSelectedIds(new Set());
    const timer = setTimeout(() => {
      runSearch(0);
    }, 150);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    query,
    searchContent,
    locationStatus,
    category,
    sourceAccount,
    sourceChannel,
    sourceLabelFilter,
    tagFilter,
    timePreset,
    customFrom,
    customTo,
    sortBy,
    sortDir,
    refreshSignal,
  ]);

  const handlePageChange = (nextPage: number) => {
    setPage(nextPage);
    setSelectedIds(new Set());
    runSearch(nextPage);
  };

  const handleInspect = async (file: FileRecord) => {
    setInspectedFile(file);
    setPreviewData(null);
    setPreviewLoading(true);
    try {
      const data = await api.getFilePreview(file.id);
      setPreviewData(data);
    } catch {
      setPreviewData(null);
    } finally {
      setPreviewLoading(false);
    }
  };

  const handleReset = () => {
    setQuery("");
    setSearchContent(true);
    setLocationStatus("all");
    setCategory("all");
    setSourceAccount("all");
    setSourceChannel("all");
    setSourceLabelFilter("all");
    setTagFilter("all");
    setTimePreset("all");
    setCustomFrom("");
    setCustomTo("");
    setSortBy("modified_at");
    setSortDir("desc");
    setPage(0);
  };

  const toggleSelect = (id: number) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleSelectAll = () => {
    if (selectedIds.size === result.items.length && result.items.length > 0) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(result.items.map((i) => i.id)));
    }
  };

  const handleBatchArchive = async () => {
    const wechatIds = result.items
      .filter((i) => selectedIds.has(i.id) && i.location_status === "wechat")
      .map((i) => i.id);
    if (wechatIds.length === 0) {
      onNotify("所选文件中没有处于「微信原目录」的文件", "info");
      return;
    }
    try {
      const res = await api.executeArchive(undefined, undefined, wechatIds);
      onNotify(
        `批量归档完成：处理 ${res.moved_count + res.copied_count} 个，跳过重复 ${res.skipped_duplicate_count} 个`,
        res.failed_count > 0 ? "error" : "success"
      );
      setSelectedIds(new Set());
      onDataChanged();
      runSearch();
    } catch (err) {
      onNotify(`批量归档失败：${String(err)}`, "error");
    }
  };

  const handleBatchMetadataSave = async () => {
    const ids = Array.from(selectedIds);
    if (ids.length === 0) return;
    const tags = batchAddTags
      .split(/[,，]/)
      .map((s) => s.trim())
      .filter(Boolean);
    try {
      const updated = await api.batchUpdateMetadata(
        ids,
        batchSourceLabel.trim() || undefined,
        tags
      );
      onNotify(`已批量更新 ${updated} 个文件的来源与标签`, "success");
      setShowBatchModal(false);
      setBatchSourceLabel("");
      setBatchAddTags("");
      setSelectedIds(new Set());
      loadFacets();
      runSearch();
    } catch (err) {
      onNotify(`批量更新失败：${String(err)}`, "error");
    }
  };

  const handleExportCsv = async () => {
    try {
      const outPath = await api.pickSaveCsvPath();
      if (!outPath) return;
      const count = await api.exportCsv(buildFilter(0), outPath);
      onNotify(`已成功导出 ${count} 条文件记录至 CSV`, "success");
    } catch (err) {
      onNotify(`导出 CSV 失败：${String(err)}`, "error");
    }
  };

  const handleOpen = async (path: string) => {
    try {
      await api.openFile(path);
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleReveal = async (path: string) => {
    try {
      await api.revealInExplorer(path);
    } catch (err) {
      onNotify(String(err), "error");
    }
  };

  const handleArchiveSingle = async (file: FileRecord) => {
    try {
      const res = await api.executeArchive(undefined, undefined, [file.id]);
      if (res.failed_count > 0) {
        onNotify(res.errors[0] || "归档失败", "error");
      } else if (res.skipped_duplicate_count > 0) {
        onNotify("归档库中已存在相同内容文件，已按策略跳过", "info");
      } else {
        onNotify(`已归档「${file.file_name}」`, "success");
      }
      setInspectedFile(null);
      onDataChanged();
      runSearch();
    } catch (err) {
      onNotify(`归档失败：${String(err)}`, "error");
    }
  };

  const openEditModal = (file: FileRecord) => {
    setEditingFile(file);
    setEditSourceLabel(file.source_label);
    setEditTagsInput(file.tags.join(", "));
  };

  const saveEditModal = async () => {
    if (!editingFile) return;
    try {
      const tags = editTagsInput
        .split(/[,，]/)
        .map((s) => s.trim())
        .filter(Boolean);
      await api.updateFileMetadata(editingFile.id, editSourceLabel, tags);
      setEditingFile(null);
      if (inspectedFile && inspectedFile.id === editingFile.id) {
        setInspectedFile({
          ...inspectedFile,
          source_label: editSourceLabel.trim() || inspectedFile.source_label,
          tags,
        });
      }
      onNotify("已更新文件来源与标签", "success");
      loadFacets();
      runSearch();
    } catch (err) {
      onNotify(`保存失败：${String(err)}`, "error");
    }
  };

  const totalPages = Math.max(1, Math.ceil(result.total / PAGE_SIZE));

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">多维文件检索（支持正文全文检索）</h1>
          <p className="page-desc">
            支持按文件名、PDF/Word/Excel/PPT/TXT 正文内容、类型、来源（账号/渠道/来源标签）与时间区间极速查找。
          </p>
        </div>
        <div className="header-actions">
          <div className="segmented">
            {[
              { id: "all", label: "全部" },
              { id: "wechat", label: "微信原目录" },
              { id: "archived", label: "已归档" },
              { id: "quarantined", label: "隔离区" },
            ].map((opt) => (
              <button
                key={opt.id}
                className={locationStatus === opt.id ? "active" : ""}
                onClick={() => setLocationStatus(opt.id)}
              >
                {opt.label}
              </button>
            ))}
          </div>
          <button
            className="btn btn-sm"
            onClick={handleExportCsv}
            disabled={result.total === 0}
          >
            <Download size={14} />
            <span>导出 CSV</span>
          </button>
        </div>
      </div>

      <div className="card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        <div className="filter-bar">
          <div className="search-input-wrap">
            <Search size={15} />
            <input
              ref={searchInputRef}
              className="input"
              placeholder={
                searchContent
                  ? "搜索文件名、文档正文内容（PDF/Word/Excel/TXT）、来源或标签..."
                  : "搜索文件名、扩展名、来源或标签..."
              }
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>

          <button
            className={`btn btn-sm ${searchContent ? "btn-primary" : ""}`}
            title="开启后将通过本地 SQLite FTS5 索引搜索文档内部正文"
            onClick={() => setSearchContent((v) => !v)}
          >
            <FileText size={14} />
            <span>{searchContent ? "含正文全文检索" : "仅搜文件名"}</span>
          </button>

          <select
            className="select"
            value={category}
            onChange={(e) => setCategory(e.target.value)}
          >
            <option value="all">全部类型</option>
            {Object.entries(CATEGORY_META).map(([k, v]) => (
              <option key={k} value={k}>
                {v.label}
              </option>
            ))}
          </select>

          <select
            className="select"
            value={sourceAccount}
            onChange={(e) => setSourceAccount(e.target.value)}
          >
            <option value="all">全部账号</option>
            {facets.accounts.map((acc) => (
              <option key={acc} value={acc}>
                {acc === "archive" ? "归档库" : acc}
              </option>
            ))}
          </select>

          <select
            className="select"
            value={sourceChannel}
            onChange={(e) => setSourceChannel(e.target.value)}
          >
            <option value="all">全部渠道</option>
            <option value="chat_file">聊天文件</option>
            <option value="chat_video">聊天视频</option>
            <option value="archive">归档库</option>
          </select>

          {facets.labels.length > 0 && (
            <select
              className="select"
              value={sourceLabelFilter}
              onChange={(e) => setSourceLabelFilter(e.target.value)}
            >
              <option value="all">全部来源名称</option>
              {facets.labels.map((lbl) => (
                <option key={lbl} value={lbl}>
                  {lbl}
                </option>
              ))}
            </select>
          )}

          {facets.tags.length > 0 && (
            <select
              className="select"
              value={tagFilter}
              onChange={(e) => setTagFilter(e.target.value)}
            >
              <option value="all">全部标签</option>
              {facets.tags.map((t) => (
                <option key={t} value={t}>
                  #{t}
                </option>
              ))}
            </select>
          )}
        </div>

        <div className="filter-bar" style={{ justifyContent: "space-between" }}>
          <div className="filter-bar">
            <select
              className="select"
              value={timePreset}
              onChange={(e) => setTimePreset(e.target.value)}
            >
              <option value="all">全部时间</option>
              <option value="last7">近 7 天</option>
              <option value="last30">近 30 天</option>
              <option value="older30">30 天前</option>
              <option value="older90">90 天前</option>
              <option value="custom">自定义日期...</option>
            </select>

            {timePreset === "custom" && (
              <>
                <input
                  type="date"
                  className="input"
                  value={customFrom}
                  onChange={(e) => setCustomFrom(e.target.value)}
                />
                <span style={{ color: "var(--text-muted)" }}>至</span>
                <input
                  type="date"
                  className="input"
                  value={customTo}
                  onChange={(e) => setCustomTo(e.target.value)}
                />
              </>
            )}

            <select
              className="select"
              value={`${sortBy}:${sortDir}`}
              onChange={(e) => {
                const [by, dir] = e.target.value.split(":") as [
                  "modified_at" | "size_bytes" | "file_name",
                  "asc" | "desc",
                ];
                setSortBy(by);
                setSortDir(dir);
              }}
            >
              <option value="modified_at:desc">时间：新 → 旧</option>
              <option value="modified_at:asc">时间：旧 → 新</option>
              <option value="size_bytes:desc">大小：大 → 小</option>
              <option value="size_bytes:asc">大小：小 → 大</option>
              <option value="file_name:asc">文件名：A → Z</option>
            </select>

            <button className="btn btn-sm" onClick={handleReset}>
              <RotateCcw size={13} />
              <span>重置</span>
            </button>
          </div>

          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
            {loading
              ? "正在检索..."
              : `匹配 ${result.total} 个文件 · 合计 ${formatBytes(result.total_size)}`}
          </div>
        </div>
      </div>

      <div className="table-wrap">
        {result.items.length > 0 ? (
          <table>
            <thead>
              <tr>
                <th style={{ width: 36 }}>
                  <input
                    type="checkbox"
                    checked={
                      result.items.length > 0 &&
                      selectedIds.size === result.items.length
                    }
                    onChange={toggleSelectAll}
                  />
                </th>
                <th>文件名与正文命中预览</th>
                <th>类型</th>
                <th>来源 / 标签</th>
                <th>状态</th>
                <th>大小</th>
                <th>时间</th>
                <th style={{ textAlign: "right" }}>操作</th>
              </tr>
            </thead>
            <tbody>
              {result.items.map((item) => {
                const cat = getCategoryMeta(item.category);
                const loc = getLocationBadge(item.location_status);
                const isSelected = selectedIds.has(item.id);
                return (
                  <tr
                    key={item.id}
                    className={isSelected ? "selected-row" : ""}
                    onClick={() => handleInspect(item)}
                    style={{ cursor: "pointer" }}
                  >
                    <td onClick={(e) => e.stopPropagation()}>
                      <input
                        type="checkbox"
                        checked={isSelected}
                        onChange={() => toggleSelect(item.id)}
                      />
                    </td>
                    <td>
                      <div className="file-name-cell">
                        <span
                          className="file-name-main"
                          title={item.file_name}
                          onDoubleClick={(e) => {
                            e.stopPropagation();
                            handleOpen(item.current_path);
                          }}
                        >
                          {item.file_name}
                        </span>
                        {item.match_snippet ? (
                          <span className="match-snippet" title={item.match_snippet}>
                            正文命中：{item.match_snippet}
                          </span>
                        ) : (
                          <span className="file-path-sub" title={item.current_path}>
                            {item.current_path}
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
                    <td>
                      <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                        <span style={{ fontSize: 12.5 }}>
                          {item.source_chat_name || item.source_label}
                        </span>
                        {item.tags.length > 0 && (
                          <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
                            {item.tags.map((t) => (
                              <span key={t} className="tag-pill">
                                #{t}
                              </span>
                            ))}
                          </div>
                        )}
                      </div>
                    </td>
                    <td>
                      <span className={`badge ${loc.className}`}>{loc.label}</span>
                    </td>
                    <td className="num">{formatBytes(item.size_bytes)}</td>
                    <td className="num" style={{ color: "var(--text-secondary)", fontSize: 12.5 }}>
                      {formatDateTime(item.modified_at)}
                    </td>
                    <td onClick={(e) => e.stopPropagation()}>
                      <div
                        style={{
                          display: "flex",
                          justifyContent: "flex-end",
                          gap: 3,
                        }}
                      >
                        <button
                          className="btn btn-ghost btn-sm"
                          title="快速预览详情"
                          onClick={() => handleInspect(item)}
                        >
                          <Eye size={14} />
                        </button>
                        <button
                          className="btn btn-ghost btn-sm"
                          title="打开文件"
                          onClick={() => handleOpen(item.current_path)}
                        >
                          <ExternalLink size={14} />
                        </button>
                        <button
                          className="btn btn-ghost btn-sm"
                          title="定位文件夹"
                          onClick={() => handleReveal(item.current_path)}
                        >
                          <FolderOpen size={14} />
                        </button>
                        <button
                          className="btn btn-ghost btn-sm"
                          title="编辑来源与标签"
                          onClick={() => openEditModal(item)}
                        >
                          <Tag size={14} />
                        </button>
                        {item.location_status === "wechat" && (
                          <button
                            className="btn btn-ghost btn-sm"
                            title="立即归档"
                            onClick={() => handleArchiveSingle(item)}
                          >
                            <Archive size={14} color="#059669" />
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        ) : (
          <div className="empty-state">
            <Search size={28} color="#94a3b8" />
            <div>没有找到匹配的文件</div>
            <div style={{ fontSize: 12 }}>
              尝试调整筛选条件，或点击左侧「扫描并刷新索引」。
            </div>
          </div>
        )}
      </div>

      {result.total > PAGE_SIZE && (
        <div className="pagination-bar">
          <span>
            第 {page + 1} / {totalPages} 页（显示 {page * PAGE_SIZE + 1} -{" "}
            {Math.min((page + 1) * PAGE_SIZE, result.total)} / 共 {result.total} 项）
          </span>
          <div style={{ display: "flex", gap: 6 }}>
            <button
              className="btn btn-sm"
              disabled={page === 0}
              onClick={() => handlePageChange(page - 1)}
            >
              <ChevronLeft size={14} />
              <span>上一页</span>
            </button>
            <button
              className="btn btn-sm"
              disabled={page + 1 >= totalPages}
              onClick={() => handlePageChange(page + 1)}
            >
              <span>下一页</span>
              <ChevronRight size={14} />
            </button>
          </div>
        </div>
      )}

      {selectedIds.size > 0 && (
        <div className="batch-bar">
          <span style={{ fontSize: 13 }}>
            已勾选 <strong>{selectedIds.size}</strong> 个文件
          </span>
          <div className="header-actions">
            <button className="btn btn-sm" onClick={() => setShowBatchModal(true)}>
              <Tag size={14} />
              <span>批量打标签 / 改来源</span>
            </button>
            <button className="btn btn-primary btn-sm" onClick={handleBatchArchive}>
              <Archive size={14} />
              <span>批量移出归档</span>
            </button>
            <button
              className="btn btn-ghost btn-sm"
              onClick={() => setSelectedIds(new Set())}
            >
              取消勾选
            </button>
          </div>
        </div>
      )}

      {/* Right-side File Inspector & Live Preview Drawer */}
      {inspectedFile && (
        <div
          className="inspector-overlay"
          onClick={() => setInspectedFile(null)}
        >
          <aside
            className="inspector-drawer"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="inspector-head">
              <div style={{ minWidth: 0 }}>
                <div className="file-name-main" title={inspectedFile.file_name}>
                  {inspectedFile.file_name}
                </div>
                <div style={{ fontSize: 12, color: "var(--text-muted)", marginTop: 2 }}>
                  {formatBytes(inspectedFile.size_bytes)} ·{" "}
                  {getCategoryMeta(inspectedFile.category).label}
                </div>
              </div>
              <button
                className="btn btn-ghost btn-sm"
                onClick={() => setInspectedFile(null)}
              >
                <X size={16} />
              </button>
            </div>

            <div className="inspector-body">
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <button
                  className="btn btn-primary btn-sm"
                  onClick={() => handleOpen(inspectedFile.current_path)}
                >
                  <ExternalLink size={14} />
                  <span>打开文件</span>
                </button>
                <button
                  className="btn btn-sm"
                  onClick={() => handleReveal(inspectedFile.current_path)}
                >
                  <FolderOpen size={14} />
                  <span>定位位置</span>
                </button>
                <button
                  className="btn btn-sm"
                  onClick={() => openEditModal(inspectedFile)}
                >
                  <Tag size={14} />
                  <span>编辑来源/标签</span>
                </button>
                {inspectedFile.location_status === "wechat" && (
                  <button
                    className="btn btn-sm"
                    onClick={() => handleArchiveSingle(inspectedFile)}
                  >
                    <Archive size={14} color="#059669" />
                    <span>移出归档</span>
                  </button>
                )}
              </div>

              {previewData && previewData.duplicate_count > 0 && (
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 8,
                    padding: "8px 12px",
                    borderRadius: 8,
                    background: "var(--warning-soft)",
                    color: "var(--warning)",
                    fontSize: 12.5,
                  }}
                >
                  <CopyCheck size={15} />
                  <span>
                    检测到库内还有 <strong>{previewData.duplicate_count}</strong>{" "}
                    份完全相同的副本，可在「去重与隔离区」清理。
                  </span>
                </div>
              )}

              <div>
                <div className="form-label" style={{ marginBottom: 8 }}>
                  内容快速预览
                </div>
                <div className="preview-box">
                  {previewLoading ? (
                    <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                      正在加载预览...
                    </div>
                  ) : previewData?.kind === "image" && previewData.content ? (
                    <img src={previewData.content} alt={inspectedFile.file_name} />
                  ) : previewData?.kind === "text" && previewData.content ? (
                    <>
                      <pre className="preview-text">{previewData.content}</pre>
                      {previewData.truncated && (
                        <div style={{ fontSize: 11, color: "var(--text-muted)", marginTop: 8 }}>
                          （仅预览前 6000 字符，完整内容请点击「打开文件」）
                        </div>
                      )}
                    </>
                  ) : (
                    <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                      此文件格式暂不支持内联文本/图像预览，可点击上方「打开文件」使用系统默认应用查看。
                    </div>
                  )}
                </div>
              </div>

              <div>
                <div className="form-label" style={{ marginBottom: 8 }}>
                  文件元数据
                </div>
                <div className="meta-kv">
                  <span className="meta-k">当前状态</span>
                  <span className="meta-v">
                    <span
                      className={`badge ${getLocationBadge(inspectedFile.location_status).className}`}
                    >
                      {getLocationBadge(inspectedFile.location_status).label}
                    </span>
                  </span>

                  <span className="meta-k">来源标识</span>
                  <span className="meta-v">{inspectedFile.source_label}</span>

                  <span className="meta-k">所属账号</span>
                  <span className="meta-v">{inspectedFile.source_account}</span>

                  <span className="meta-k">标签</span>
                  <span className="meta-v">
                    {inspectedFile.tags.length > 0 ? (
                      <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
                        {inspectedFile.tags.map((t) => (
                          <span key={t} className="tag-pill">
                            #{t}
                          </span>
                        ))}
                      </div>
                    ) : (
                      "—"
                    )}
                  </span>

                  <span className="meta-k">修改时间</span>
                  <span className="meta-v num">
                    {formatDateTime(inspectedFile.modified_at)}
                  </span>

                  {inspectedFile.archived_at && (
                    <>
                      <span className="meta-k">归档时间</span>
                      <span className="meta-v num">
                        {formatDateTime(inspectedFile.archived_at)}
                      </span>
                    </>
                  )}

                  <span className="meta-k">当前路径</span>
                  <span className="meta-v" style={{ fontSize: 11.5 }}>
                    {inspectedFile.current_path}
                  </span>

                  <span className="meta-k">原始路径</span>
                  <span className="meta-v" style={{ fontSize: 11.5 }}>
                    {inspectedFile.original_path}
                  </span>

                  <span className="meta-k">SHA-256</span>
                  <span className="meta-v" style={{ fontSize: 11, fontFamily: "monospace" }}>
                    {inspectedFile.sha256 || "未计算（大文件按需计算）"}
                  </span>
                </div>
              </div>
            </div>
          </aside>
        </div>
      )}

      {/* Single Edit Modal */}
      {editingFile && (
        <div className="modal-backdrop" onClick={() => setEditingFile(null)}>
          <div className="modal-box" onClick={(e) => e.stopPropagation()}>
            <h3 style={{ margin: 0, fontSize: 16 }}>编辑来源与标签</h3>
            <div style={{ fontSize: 12.5, color: "var(--text-muted)", wordBreak: "break-all" }}>
              {editingFile.file_name}
            </div>
            <div className="form-row">
              <label className="form-label">来源名称（如项目组 / 客户名 / 微信群名）</label>
              <input
                className="input"
                value={editSourceLabel}
                onChange={(e) => setEditSourceLabel(e.target.value)}
                placeholder="例如：产品需求群 / 财务部"
              />
            </div>
            <div className="form-row">
              <label className="form-label">自定义标签（逗号分隔）</label>
              <input
                className="input"
                value={editTagsInput}
                onChange={(e) => setEditTagsInput(e.target.value)}
                placeholder="例如：合同, 2026Q4, 重要"
              />
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
              <button className="btn" onClick={() => setEditingFile(null)}>
                取消
              </button>
              <button className="btn btn-primary" onClick={saveEditModal}>
                保存修改
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Batch Metadata Modal */}
      {showBatchModal && (
        <div
          className="modal-backdrop"
          onClick={() => setShowBatchModal(false)}
        >
          <div className="modal-box" onClick={(e) => e.stopPropagation()}>
            <h3 style={{ margin: 0, fontSize: 16 }}>
              批量编辑 {selectedIds.size} 个文件
            </h3>
            <div className="form-row">
              <label className="form-label">统一修改来源名称（留空则保持原值）</label>
              <input
                className="input"
                value={batchSourceLabel}
                onChange={(e) => setBatchSourceLabel(e.target.value)}
                placeholder="例如：2026年终项目群"
              />
            </div>
            <div className="form-row">
              <label className="form-label">批量追加标签（逗号分隔，不会覆盖原有标签）</label>
              <input
                className="input"
                value={batchAddTags}
                onChange={(e) => setBatchAddTags(e.target.value)}
                placeholder="例如：重点归档, 客户A"
              />
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
              <button className="btn" onClick={() => setShowBatchModal(false)}>
                取消
              </button>
              <button
                className="btn btn-primary"
                onClick={handleBatchMetadataSave}
              >
                应用批量修改
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
