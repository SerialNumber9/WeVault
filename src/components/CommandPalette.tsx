import { useEffect, useRef, useState } from "react";
import {
  Archive,
  CopyCheck,
  FileText,
  FolderSearch,
  Moon,
  RefreshCw,
  Search,
  Settings,
  Sparkles,
  Sun,
} from "lucide-react";
import { api } from "../api";
import type { FileRecord, NavTab } from "../types";
import { formatBytes, getCategoryMeta } from "../utils/format";

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  effectiveTheme: "light" | "dark";
  onNavigate: (tab: NavTab) => void;
  onScan: () => void;
  onToggleTheme: () => void;
  onNotify: (msg: string, type?: "info" | "success" | "error") => void;
}

interface QuickAction {
  id: string;
  label: string;
  hint: string;
  icon: typeof Search;
  run: () => void;
}

export function CommandPalette({
  open,
  onClose,
  effectiveTheme,
  onNavigate,
  onScan,
  onToggleTheme,
  onNotify,
}: CommandPaletteProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [files, setFiles] = useState<FileRecord[]>([]);
  const [activeIndex, setActiveIndex] = useState(0);

  const actions: QuickAction[] = [
    {
      id: "act_scan",
      label: "立即扫描并更新全文索引",
      hint: "F5",
      icon: RefreshCw,
      run: () => {
        onClose();
        onScan();
      },
    },
    {
      id: "act_archive",
      label: "前往超期文件自动归档",
      hint: "移出微信",
      icon: Archive,
      run: () => {
        onClose();
        onNavigate("archive");
      },
    },
    {
      id: "act_dedup",
      label: "前往硬链接无损去重中心",
      hint: "释放空间",
      icon: CopyCheck,
      run: () => {
        onClose();
        onNavigate("dedup");
      },
    },
    {
      id: "act_explorer",
      label: "打开多维检索与正文全文搜索",
      hint: "FTS5",
      icon: FolderSearch,
      run: () => {
        onClose();
        onNavigate("explorer");
      },
    },
    {
      id: "act_rules",
      label: "管理智能来源与自动打标规则",
      hint: "自动化",
      icon: Sparkles,
      run: () => {
        onClose();
        onNavigate("rules");
      },
    },
    {
      id: "act_theme",
      label: effectiveTheme === "dark" ? "切换到浅色主题" : "切换到深色主题",
      hint: "外观",
      icon: effectiveTheme === "dark" ? Sun : Moon,
      run: () => {
        onClose();
        onToggleTheme();
      },
    },
    {
      id: "act_settings",
      label: "打开存储路径、归档模板与定时设置",
      hint: "配置",
      icon: Settings,
      run: () => {
        onClose();
        onNavigate("settings");
      },
    },
  ];

  useEffect(() => {
    if (open) {
      setQuery("");
      setFiles([]);
      setActiveIndex(0);
      setTimeout(() => inputRef.current?.focus(), 20);
    }
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const trimmed = query.trim();
    if (!trimmed) {
      setFiles([]);
      setActiveIndex(0);
      return;
    }
    const timer = setTimeout(async () => {
      try {
        const res = await api.searchFiles({
          query: trimmed,
          search_content: true,
          limit: 8,
          offset: 0,
        });
        setFiles(res.items);
        setActiveIndex(0);
      } catch {
        setFiles([]);
      }
    }, 100);
    return () => clearTimeout(timer);
  }, [open, query]);

  if (!open) return null;

  const qLower = query.trim().toLowerCase();
  const filteredActions = qLower
    ? actions.filter(
        (a) =>
          a.label.toLowerCase().includes(qLower) ||
          a.hint.toLowerCase().includes(qLower)
      )
    : actions;

  type PaletteRow =
    | { kind: "file"; file: FileRecord }
    | { kind: "action"; action: QuickAction };

  const rows: PaletteRow[] = [
    ...files.map((file): PaletteRow => ({ kind: "file", file })),
    ...filteredActions.map((action): PaletteRow => ({ kind: "action", action })),
  ];

  const executeRow = async (row: PaletteRow | undefined) => {
    if (!row) return;
    if (row.kind === "action") {
      row.action.run();
    } else {
      onClose();
      try {
        await api.openFile(row.file.current_path);
      } catch (err) {
        onNotify(String(err), "error");
      }
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setActiveIndex((i) => (rows.length > 0 ? (i + 1) % rows.length : 0));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActiveIndex((i) =>
        rows.length > 0 ? (i - 1 + rows.length) % rows.length : 0
      );
    } else if (e.key === "Enter") {
      e.preventDefault();
      executeRow(rows[activeIndex]);
    }
  };

  return (
    <div className="palette-backdrop" onClick={onClose}>
      <div
        className="palette-box"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={handleKeyDown}
      >
        <div className="palette-input-row">
          <Search size={18} color="var(--accent)" />
          <input
            ref={inputRef}
            className="palette-input"
            placeholder="输入文件名、文档正文关键词（FTS5），或快捷命令..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <kbd className="palette-kbd">ESC</kbd>
        </div>

        <div className="palette-list">
          {files.length > 0 && (
            <div className="palette-section-title">匹配文件（点击或回车直接打开）</div>
          )}
          {rows.map((row, idx) => {
            const isActive = idx === activeIndex;
            if (row.kind === "file") {
              const cat = getCategoryMeta(row.file.category);
              return (
                <button
                  key={`f-${row.file.id}`}
                  className={`palette-item ${isActive ? "active" : ""}`}
                  onMouseEnter={() => setActiveIndex(idx)}
                  onClick={() => executeRow(row)}
                >
                  <div className="palette-item-left">
                    <FileText size={16} color={cat.color} />
                    <div style={{ minWidth: 0, textAlign: "left" }}>
                      <div className="file-name-main">{row.file.file_name}</div>
                      <div className="file-path-sub">
                        {row.file.match_snippet
                          ? `正文命中：${row.file.match_snippet}`
                          : row.file.source_label}
                      </div>
                    </div>
                  </div>
                  <span className="num" style={{ fontSize: 12, color: "var(--text-muted)" }}>
                    {formatBytes(row.file.size_bytes)}
                  </span>
                </button>
              );
            }

            const showActionHeader =
              idx === files.length && filteredActions.length > 0;
            const Icon = row.action.icon;
            return (
              <div key={row.action.id}>
                {showActionHeader && (
                  <div className="palette-section-title">快捷操作</div>
                )}
                <button
                  className={`palette-item ${isActive ? "active" : ""}`}
                  onMouseEnter={() => setActiveIndex(idx)}
                  onClick={() => executeRow(row)}
                >
                  <div className="palette-item-left">
                    <Icon size={16} color="var(--text-secondary)" />
                    <span>{row.action.label}</span>
                  </div>
                  <span className="tag-pill">{row.action.hint}</span>
                </button>
              </div>
            );
          })}

          {rows.length === 0 && (
            <div style={{ padding: "24px 16px", textAlign: "center", color: "var(--text-muted)", fontSize: 13 }}>
              没有找到匹配的文件或命令
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
