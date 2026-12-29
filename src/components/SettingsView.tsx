import { useEffect, useState } from "react";
import {
  Clock,
  FolderPlus,
  FolderSearch,
  Info,
  RefreshCw,
  Save,
  Trash2,
} from "lucide-react";
import { api } from "../api";
import type { AppSettings, WeChatDetectionResult } from "../types";
import { formatBytes } from "../utils/format";

interface SettingsViewProps {
  settings: AppSettings | null;
  detection: WeChatDetectionResult | null;
  onSettingsSaved: (next: AppSettings) => void;
  onRedetect: () => Promise<void>;
  onNotify: (msg: string, type?: "info" | "success" | "error") => void;
}

function previewArchiveTemplate(root: string, tpl: string): string {
  const base = root || "D:\\WeVaultArchive";
  switch (tpl) {
    case "month_category":
      return `${base}\\2026-12\\文档\\合同.pdf`;
    case "account_category_month":
      return `${base}\\工作微信号\\文档\\2026-12\\合同.pdf`;
    case "source_month":
      return `${base}\\法务_合同\\2026-12\\合同.pdf`;
    case "month_only":
      return `${base}\\2026-12\\合同.pdf`;
    default:
      return `${base}\\文档\\2026-12\\合同.pdf`;
  }
}

export function SettingsView({
  settings,
  detection,
  onSettingsSaved,
  onRedetect,
  onNotify,
}: SettingsViewProps) {
  const [draft, setDraft] = useState<AppSettings | null>(settings);
  const [saving, setSaving] = useState(false);
  const [detecting, setDetecting] = useState(false);

  useEffect(() => {
    if (settings) {
      setDraft({
        ...settings,
        account_aliases: { ...settings.account_aliases },
      });
    }
  }, [settings]);

  if (!draft) return null;

  const handlePickArchive = async () => {
    const dir = await api.pickDirectory("选择归档目标根目录");
    if (dir) setDraft({ ...draft, archive_root: dir });
  };

  const handlePickQuarantine = async () => {
    const dir = await api.pickDirectory("选择安全隔离区目录");
    if (dir) setDraft({ ...draft, quarantine_root: dir });
  };

  const handleAddCustomWechatRoot = async () => {
    const dir = await api.pickDirectory(
      "选择微信/企业微信数据目录（xwechat_files / WeChat Files / WXWork）"
    );
    if (dir && !draft.wechat_roots.includes(dir)) {
      setDraft({ ...draft, wechat_roots: [...draft.wechat_roots, dir] });
    }
  };

  const handleRemoveWechatRoot = (target: string) => {
    setDraft({
      ...draft,
      wechat_roots: draft.wechat_roots.filter((r) => r !== target),
    });
  };

  const handleAliasChange = (accountId: string, value: string) => {
    setDraft({
      ...draft,
      account_aliases: {
        ...draft.account_aliases,
        [accountId]: value,
      },
    });
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      const saved = await api.saveSettings(draft);
      onSettingsSaved(saved);
      await onRedetect();
      onNotify("全部配置已保存并立即生效", "success");
    } catch (err) {
      onNotify(`保存设置失败：${String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  };

  const handleRedetectClick = async () => {
    setDetecting(true);
    try {
      await onRedetect();
      onNotify("已完成微信与企业微信目录重新探测", "success");
    } finally {
      setDetecting(false);
    }
  };

  return (
    <>
      <div className="page-header">
        <div>
          <p className="page-desc" style={{ margin: 0 }}>
            管理微信 4.x / 3.x / 企业微信自动探测路径、归档目录模板、实时监听、开机自启与定时归档。
          </p>
        </div>
        <div className="header-actions">
          <button
            className="btn"
            onClick={handleRedetectClick}
            disabled={detecting}
          >
            <RefreshCw size={15} className={detecting ? "spin" : ""} />
            <span>重新自动探测</span>
          </button>
          <button
            className="btn btn-primary"
            onClick={handleSave}
            disabled={saving}
          >
            <Save size={15} />
            <span>{saving ? "保存中..." : "保存全部配置"}</span>
          </button>
        </div>
      </div>

      <div className="two-col">
        <div className="card form-grid">
          <h2 className="card-title">核心存储位置与归档结构</h2>

          <div className="form-row">
            <label className="form-label">目标归档库根目录</label>
            <div className="path-picker">
              <input
                className="input"
                value={draft.archive_root}
                onChange={(e) => setDraft({ ...draft, archive_root: e.target.value })}
                placeholder="例如：D:\WeVaultArchive"
              />
              <button className="btn" onClick={handlePickArchive}>
                <FolderSearch size={15} />
                <span>浏览</span>
              </button>
            </div>
          </div>

          <div className="form-row">
            <label className="form-label">归档文件夹组织模板</label>
            <select
              className="select"
              value={draft.archive_template}
              onChange={(e) =>
                setDraft({ ...draft, archive_template: e.target.value })
              }
            >
              <option value="category_month">按「类型 / 年月」（推荐，如 文档/2026-12）</option>
              <option value="month_category">按「年月 / 类型」（如 2026-12/文档）</option>
              <option value="account_category_month">按「账号 / 类型 / 年月」（适合多微信号/企业微信）</option>
              <option value="source_month">按「来源标签 / 年月」（配合智能规则，如 法务_合同/2026-12）</option>
              <option value="month_only">仅按「年月」平铺（如 2026-12）</option>
            </select>
            <span className="form-hint">
              路径预览：<code>{previewArchiveTemplate(draft.archive_root, draft.archive_template)}</code>
            </span>
          </div>

          <div className="form-row">
            <label className="form-label">安全隔离区目录</label>
            <div className="path-picker">
              <input
                className="input"
                value={draft.quarantine_root}
                onChange={(e) =>
                  setDraft({ ...draft, quarantine_root: e.target.value })
                }
              />
              <button className="btn" onClick={handlePickQuarantine}>
                <FolderSearch size={15} />
                <span>浏览</span>
              </button>
            </div>
          </div>

          <div className="form-row">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <label className="form-label">手动补充微信 / 企业微信目录（自动识别优先）</label>
              <button className="btn btn-sm" onClick={handleAddCustomWechatRoot}>
                <FolderPlus size={14} />
                <span>添加目录</span>
              </button>
            </div>
            {draft.wechat_roots.length > 0 ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {draft.wechat_roots.map((r) => (
                  <div
                    key={r}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      padding: "7px 10px",
                      border: "1px solid var(--border)",
                      borderRadius: 8,
                      fontSize: 12.5,
                    }}
                  >
                    <span style={{ wordBreak: "break-all" }}>{r}</span>
                    <button
                      className="btn btn-ghost btn-sm"
                      onClick={() => handleRemoveWechatRoot(r)}
                    >
                      <Trash2 size={14} color="#dc2626" />
                    </button>
                  </div>
                ))}
              </div>
            ) : (
              <span className="form-hint">
                自动识别微信 4.x (`xwechat_files`)、微信 3.x (`WeChat Files`) 与企业微信 (`WXWork`)。
              </span>
            )}
          </div>
        </div>

        <div className="card form-grid">
          <h2 className="card-title">归档、索引与去重策略</h2>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 12 }}>
            <div className="form-row">
              <label className="form-label">默认超期天数</label>
              <input
                type="number"
                min={0}
                max={3650}
                className="input"
                value={draft.overdue_days}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    overdue_days: Math.max(0, Number(e.target.value) || 0),
                  })
                }
              />
            </div>

            <div className="form-row">
              <label className="form-label">界面外观主题</label>
              <select
                className="select"
                value={draft.theme}
                onChange={(e) => setDraft({ ...draft, theme: e.target.value })}
              >
                <option value="light">浅色模式</option>
                <option value="dark">深色模式</option>
                <option value="system">跟随系统</option>
              </select>
            </div>
          </div>

          <div className="form-row">
            <label className="form-label">迁移执行模式</label>
            <select
              className="select"
              value={draft.move_mode}
              onChange={(e) => setDraft({ ...draft, move_mode: e.target.value })}
            >
              <option value="move">安全移出（移至归档库并释放微信空间，推荐）</option>
              <option value="copy">仅复制归档（在微信原目录保留副本）</option>
            </select>
          </div>

          <div className="form-row">
            <label className="form-label">归档遇重复文件策略</label>
            <select
              className="select"
              value={draft.duplicate_strategy}
              onChange={(e) =>
                setDraft({ ...draft, duplicate_strategy: e.target.value })
              }
            >
              <option value="skip_keep_source">跳过归档（保留微信原文件）</option>
              <option value="dedup_quarantine_source">将微信中多余重复文件移入隔离区释放空间</option>
              <option value="archive_anyway">自动重命名仍然归档</option>
            </select>
          </div>

          <div
            className="wx-switch-row"
            onClick={() =>
              setDraft({ ...draft, include_videos: !draft.include_videos })
            }
          >
            <div>
              <div className="wx-switch-text">纳入微信聊天视频</div>
              <div className="wx-switch-sub">
                扫描 <code>msg\video</code> / <code>Cache\Video</code>，自动忽略封面图，绝不动数据库和图片
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={draft.include_videos}
              className={`wx-switch ${draft.include_videos ? "checked" : ""}`}
            />
          </div>

          <div
            className="wx-switch-row"
            onClick={() =>
              setDraft({
                ...draft,
                enable_content_index: !draft.enable_content_index,
              })
            }
          >
            <div>
              <div className="wx-switch-text">启用文档正文全文索引（SQLite FTS5）</div>
              <div className="wx-switch-sub">
                支持搜索 PDF / Word / Excel / PPT / TXT 内部文字内容
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={draft.enable_content_index}
              className={`wx-switch ${draft.enable_content_index ? "checked" : ""}`}
            />
          </div>

          <div
            className="wx-switch-row"
            onClick={() =>
              setDraft({ ...draft, clean_empty_dirs: !draft.clean_empty_dirs })
            }
          >
            <div>
              <div className="wx-switch-text">归档后自动清理空月份目录</div>
              <div className="wx-switch-sub">
                仅清理变空的月份子目录，硬保护 <code>file</code> / <code>video</code> 根目录
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={draft.clean_empty_dirs}
              className={`wx-switch ${draft.clean_empty_dirs ? "checked" : ""}`}
            />
          </div>

          <div
            className="wx-switch-row"
            onClick={() =>
              setDraft({
                ...draft,
                auto_scan_on_startup: !draft.auto_scan_on_startup,
              })
            }
          >
            <div>
              <div className="wx-switch-text">启动时自动增量扫描</div>
              <div className="wx-switch-sub">打开软件后自动同步新增微信与归档文件</div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={draft.auto_scan_on_startup}
              className={`wx-switch ${draft.auto_scan_on_startup ? "checked" : ""}`}
            />
          </div>
        </div>
      </div>

      {/* Live Watcher, Scheduler, Autostart & Tray Card */}
      <div className="card form-grid">
        <h2 className="card-title">
          <Clock size={16} color="#059669" />
          <span>实时监听、定时归档与系统常驻</span>
        </h2>

        <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 14 }}>
          <div className="form-row">
            <label className="form-label">后台自动归档计划</label>
            <select
              className="select"
              value={draft.auto_archive_schedule}
              onChange={(e) =>
                setDraft({ ...draft, auto_archive_schedule: e.target.value })
              }
            >
              <option value="off">关闭（仅手动触发）</option>
              <option value="every_6h">每 6 小时静默检查并归档超期文件</option>
              <option value="daily">每天定时静默归档</option>
              <option value="weekly">每周定时静默归档</option>
            </select>
          </div>

          <div className="form-row">
            <label className="form-label">每日 / 每周触发时间</label>
            <select
              className="select"
              disabled={
                draft.auto_archive_schedule !== "daily" &&
                draft.auto_archive_schedule !== "weekly"
              }
              value={draft.auto_archive_hour}
              onChange={(e) =>
                setDraft({ ...draft, auto_archive_hour: Number(e.target.value) })
              }
            >
              {Array.from({ length: 24 }, (_, h) => (
                <option key={h} value={h}>
                  {String(h).padStart(2, "0")}:00
                </option>
              ))}
            </select>
          </div>
        </div>

        <div
          className="wx-switch-row"
          onClick={() =>
            setDraft({
              ...draft,
              enable_live_watcher: !draft.enable_live_watcher,
            })
          }
        >
          <div>
            <div className="wx-switch-text">原生文件系统实时监听</div>
            <div className="wx-switch-sub">
              微信新接收文件后自动增量建索引、提取正文并运行打标规则
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={draft.enable_live_watcher}
            className={`wx-switch ${draft.enable_live_watcher ? "checked" : ""}`}
          />
        </div>

        <div
          className="wx-switch-row"
          onClick={() =>
            setDraft({ ...draft, minimize_to_tray: !draft.minimize_to_tray })
          }
        >
          <div>
            <div className="wx-switch-text">关闭主窗口时最小化到系统托盘</div>
            <div className="wx-switch-sub">
              继续在后台运行实时监听与定时归档（右键托盘图标可彻底退出）
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={draft.minimize_to_tray}
            className={`wx-switch ${draft.minimize_to_tray ? "checked" : ""}`}
          />
        </div>

        <div
          className="wx-switch-row"
          onClick={() =>
            setDraft({ ...draft, launch_on_startup: !draft.launch_on_startup })
          }
        >
          <div>
            <div className="wx-switch-text">Windows 开机自启动</div>
            <div className="wx-switch-sub">
              开机静默驻留系统托盘，配合定时归档彻底免维护
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={draft.launch_on_startup}
            className={`wx-switch ${draft.launch_on_startup ? "checked" : ""}`}
          />
        </div>
      </div>

      {/* Accounts & Extensibility */}
      <div className="card form-grid">
        <h2 className="card-title">自动识别详情与账号来源别名</h2>
        {detection && detection.accounts.length > 0 ? (
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            {detection.accounts.map((acc) => (
              <div
                key={acc.root_path}
                style={{
                  display: "grid",
                  gridTemplateColumns: "1.3fr 1fr auto",
                  gap: 12,
                  alignItems: "center",
                  padding: "10px 12px",
                  border: "1px solid var(--border)",
                  borderRadius: 10,
                }}
              >
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>
                    {acc.account_id}{" "}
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
                  <div className="file-path-sub" title={acc.root_path}>
                    {acc.root_path}
                  </div>
                </div>
                <input
                  className="input"
                  placeholder="设置易读来源别名（如：工作微信号）"
                  value={draft.account_aliases[acc.account_id] ?? ""}
                  onChange={(e) => handleAliasChange(acc.account_id, e.target.value)}
                />
                <div className="num" style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  {acc.file_count + acc.video_count} 项 · {formatBytes(acc.total_size)}
                </div>
              </div>
            ))}
          </div>
        ) : (
          <div className="form-hint">当前未检测到微信或企业微信账号目录。</div>
        )}

        {detection && detection.detection_notes.length > 0 && (
          <div
            style={{
              background: "var(--bg-subtle)",
              borderRadius: 10,
              padding: "10px 14px",
              fontSize: 12,
              color: "var(--text-secondary)",
              display: "flex",
              flexDirection: "column",
              gap: 4,
            }}
          >
            <strong style={{ color: "var(--text-primary)" }}>自动探测日志：</strong>
            {detection.detection_notes.map((n, idx) => (
              <div key={idx}>• {n}</div>
            ))}
          </div>
        )}

        <div
          style={{
            display: "flex",
            gap: 10,
            padding: "12px 14px",
            borderRadius: 10,
            background: "var(--info-soft)",
            color: "var(--info)",
            fontSize: 12.5,
          }}
        >
          <Info size={16} style={{ flexShrink: 0, marginTop: 2 }} />
          <div>
            <strong>架构扩展位说明（好友 / 群聊来源解析）：</strong>
            当前版本采用纯文件系统安全引擎（零风控、不随微信更新失效），结合「智能规则」自动识别来源与标签；底层 Rust{" "}
            <code>SourceResolver</code> Trait 及 SQLite 表已预留 <code>source_contact</code>、<code>source_chat_name</code>、<code>source_chat_type</code> 字段，后续可无缝挂载好友/群聊解析器。
          </div>
        </div>
      </div>
    </>
  );
}
