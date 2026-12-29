import { useEffect, useState } from "react";
import { Play, Plus, Save, Sparkles, Trash2 } from "lucide-react";
import { api } from "../api";
import type { FileRule } from "../types";

interface RulesViewProps {
  onDataChanged: () => void;
  onNotify: (msg: string, type?: "info" | "success" | "error") => void;
}

export function RulesView({ onDataChanged, onNotify }: RulesViewProps) {
  const [rules, setRules] = useState<FileRule[]>([]);
  const [saving, setSaving] = useState(false);
  const [applying, setApplying] = useState(false);
  const [showAdd, setShowAdd] = useState(false);

  // New rule draft
  const [name, setName] = useState("");
  const [keywords, setKeywords] = useState("");
  const [extensions, setExtensions] = useState("");
  const [sourceLabel, setSourceLabel] = useState("");
  const [tags, setTags] = useState("");

  const loadRules = async () => {
    try {
      const list = await api.getRules();
      setRules(list);
    } catch (err) {
      onNotify(`读取规则失败：${String(err)}`, "error");
    }
  };

  useEffect(() => {
    loadRules();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const persist = async (next: FileRule[], silent = false) => {
    setSaving(true);
    try {
      const saved = await api.saveRules(next);
      setRules(saved);
      if (!silent) onNotify("智能规则已保存", "success");
    } catch (err) {
      onNotify(`保存规则失败：${String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  };

  const toggleRule = (id: string) => {
    const next = rules.map((r) =>
      r.id === id ? { ...r, enabled: !r.enabled } : r
    );
    persist(next, true);
  };

  const deleteRule = (id: string) => {
    const next = rules.filter((r) => r.id !== id);
    persist(next);
  };

  const handleAddRule = async () => {
    if (!name.trim()) {
      onNotify("请输入规则名称", "error");
      return;
    }
    const kwList = keywords
      .split(/[,，|]/)
      .map((s) => s.trim())
      .filter(Boolean);
    const extList = extensions
      .split(/[,，\s]/)
      .map((s) => s.trim().replace(/^\./, ""))
      .filter(Boolean);
    const tagList = tags
      .split(/[,，]/)
      .map((s) => s.trim())
      .filter(Boolean);

    if (kwList.length === 0 && extList.length === 0) {
      onNotify("请至少填写一个文件名关键词或扩展名条件", "error");
      return;
    }

    const newRule: FileRule = {
      id: `rule_${Date.now()}`,
      name: name.trim(),
      enabled: true,
      name_keywords: kwList,
      extensions: extList,
      assign_source_label: sourceLabel.trim() || null,
      assign_tags: tagList,
    };

    await persist([...rules, newRule]);
    setName("");
    setKeywords("");
    setExtensions("");
    setSourceLabel("");
    setTags("");
    setShowAdd(false);
  };

  const handleApplyAll = async () => {
    setApplying(true);
    try {
      const res = await api.applyRulesAll();
      onNotify(
        `规则执行完成：命中 ${res.matched_files} 个文件，已更新 ${res.updated_files} 个文件的来源与标签`,
        "success"
      );
      onDataChanged();
    } catch (err) {
      onNotify(`执行规则失败：${String(err)}`, "error");
    } finally {
      setApplying(false);
    }
  };

  return (
    <>
      <div className="page-header">
        <div>
          <p className="page-desc" style={{ margin: 0 }}>
            扫描新文件时按文件名关键词或扩展名自动识别来源并打标，让按来源与标签查找开箱即用。
          </p>
        </div>
        <div className="header-actions">
          <button className="btn" onClick={() => setShowAdd(true)}>
            <Plus size={15} />
            <span>新建规则</span>
          </button>
          <button
            className="btn btn-primary"
            disabled={applying || saving}
            onClick={handleApplyAll}
          >
            <Play size={15} />
            <span>{applying ? "正在批量应用..." : "对全部现有文件应用规则"}</span>
          </button>
        </div>
      </div>

      <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        {rules.map((rule) => (
          <div
            key={rule.id}
            className="card"
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 16,
              opacity: rule.enabled ? 1 : 0.6,
            }}
          >
            <div style={{ display: "flex", alignItems: "flex-start", gap: 14, flex: 1 }}>
              <button
                type="button"
                role="switch"
                aria-checked={rule.enabled}
                className={`wx-switch ${rule.enabled ? "checked" : ""}`}
                style={{ marginTop: 2 }}
                onClick={() => toggleRule(rule.id)}
              />
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <Sparkles size={15} color="#07c160" />
                  <strong>{rule.name}</strong>
                  {rule.assign_source_label && (
                    <span className="badge badge-archived">
                      归类来源：{rule.assign_source_label}
                    </span>
                  )}
                </div>
                <div style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>
                  {rule.name_keywords.length > 0 && (
                    <span>
                      关键词命中：
                      {rule.name_keywords.map((k) => (
                        <code key={k} style={{ marginRight: 4 }}>
                          {k}
                        </code>
                      ))}
                    </span>
                  )}
                  {rule.extensions.length > 0 && (
                    <span style={{ marginLeft: rule.name_keywords.length > 0 ? 10 : 0 }}>
                      扩展名：
                      {rule.extensions.map((e) => (
                        <code key={e} style={{ marginRight: 4 }}>
                          .{e}
                        </code>
                      ))}
                    </span>
                  )}
                </div>
                {rule.assign_tags.length > 0 && (
                  <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                    {rule.assign_tags.map((t) => (
                      <span key={t} className="tag-pill">
                        #{t}
                      </span>
                    ))}
                  </div>
                )}
              </div>
            </div>

            <button
              className="btn btn-ghost btn-sm"
              title="删除规则"
              onClick={() => deleteRule(rule.id)}
            >
              <Trash2 size={15} color="#dc2626" />
            </button>
          </div>
        ))}
      </div>

      {showAdd && (
        <div className="modal-backdrop" onClick={() => setShowAdd(false)}>
          <div className="modal-box" onClick={(e) => e.stopPropagation()}>
            <h3 style={{ margin: 0, fontSize: 16 }}>新建自动分类打标规则</h3>

            <div className="form-row">
              <label className="form-label">规则名称</label>
              <input
                className="input"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="例如：客户报价单归类"
              />
            </div>

            <div className="form-row">
              <label className="form-label">文件名关键词（逗号或 | 分隔，命中任意一个即触发）</label>
              <input
                className="input"
                value={keywords}
                onChange={(e) => setKeywords(e.target.value)}
                placeholder="例如：报价, 询价, 采购单"
              />
            </div>

            <div className="form-row">
              <label className="form-label">扩展名条件（可选，逗号分隔）</label>
              <input
                className="input"
                value={extensions}
                onChange={(e) => setExtensions(e.target.value)}
                placeholder="例如：xlsx, pdf"
              />
            </div>

            <div className="form-row">
              <label className="form-label">自动设置来源名称（可选）</label>
              <input
                className="input"
                value={sourceLabel}
                onChange={(e) => setSourceLabel(e.target.value)}
                placeholder="例如：商务报价"
              />
            </div>

            <div className="form-row">
              <label className="form-label">自动追加标签（逗号分隔）</label>
              <input
                className="input"
                value={tags}
                onChange={(e) => setTags(e.target.value)}
                placeholder="例如：报价, 重点客户"
              />
            </div>

            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
              <button className="btn" onClick={() => setShowAdd(false)}>
                取消
              </button>
              <button className="btn btn-primary" onClick={handleAddRule}>
                <Save size={14} />
                <span>保存规则</span>
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
