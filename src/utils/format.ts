export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx += 1;
  }
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

export function formatDateTime(unixSec: number | null | undefined): string {
  if (!unixSec) return "—";
  const d = new Date(unixSec * 1000);
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${y}-${m}-${day} ${hh}:${mm}`;
}

export function formatDate(unixSec: number | null | undefined): string {
  if (!unixSec) return "—";
  const d = new Date(unixSec * 1000);
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

// Harmonized with WeChat 4.x muted functional accents
export const CATEGORY_META: Record<
  string,
  { label: string; color: string; bg: string }
> = {
  document: { label: "文档", color: "#576b95", bg: "rgba(87, 107, 149, 0.13)" },
  spreadsheet: { label: "表格", color: "#07c160", bg: "rgba(7, 193, 96, 0.13)" },
  presentation: { label: "演示文稿", color: "#fa9d3b", bg: "rgba(250, 157, 59, 0.14)" },
  archive: { label: "压缩包", color: "#6467f0", bg: "rgba(100, 103, 240, 0.13)" },
  video: { label: "视频", color: "#fa5151", bg: "rgba(250, 81, 81, 0.13)" },
  image: { label: "图片", color: "#10aeff", bg: "rgba(16, 174, 255, 0.13)" },
  audio: { label: "音频", color: "#e67e22", bg: "rgba(230, 126, 34, 0.14)" },
  code_or_installer: {
    label: "代码与安装包",
    color: "#3b82f6",
    bg: "rgba(59, 130, 246, 0.13)",
  },
  other: { label: "其他", color: "#8c8c8c", bg: "rgba(140, 140, 140, 0.13)" },
};

export function getCategoryMeta(key: string) {
  return CATEGORY_META[key] ?? CATEGORY_META.other;
}

export function getLocationBadge(status: string): {
  label: string;
  className: string;
} {
  switch (status) {
    case "wechat":
      return { label: "微信原目录", className: "badge-wechat" };
    case "archived":
      return { label: "已归档", className: "badge-archived" };
    case "quarantined":
      return { label: "隔离区", className: "badge-quarantine" };
    default:
      return { label: status, className: "badge-neutral" };
  }
}
