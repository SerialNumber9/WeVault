use std::path::Path;

/// Resolved origin metadata for a discovered file.
///
/// The `source_contact`, `source_chat_name`, and `source_chat_type` fields are
/// reserved extension points so a future WeChat 4.x local database resolver
/// can enrich files with exact sender/group metadata without changing the
/// storage schema, archiver, or UI filters.
#[derive(Debug, Clone)]
pub struct ResolvedSource {
    pub source_account: String,
    pub source_channel: String,
    pub source_label: String,
    pub source_contact: Option<String>,
    pub source_chat_name: Option<String>,
    pub source_chat_type: Option<String>,
}

/// Pluggable trait for resolving the logical source of a WeChat file.
pub trait SourceResolver: Send + Sync {
    #[allow(dead_code)]
    fn name(&self) -> &'static str;

    fn resolve(
        &self,
        path: &Path,
        account_id: &str,
        channel: &str,
        account_alias: Option<&str>,
    ) -> ResolvedSource;
}

/// Default pure-filesystem resolver: zero risk, does not touch encrypted WeChat
/// databases, and works stably across WeChat 4.x and 3.x updates.
pub struct FilesystemSourceResolver;

impl SourceResolver for FilesystemSourceResolver {
    fn name(&self) -> &'static str {
        "filesystem"
    }

    fn resolve(
        &self,
        _path: &Path,
        account_id: &str,
        channel: &str,
        account_alias: Option<&str>,
    ) -> ResolvedSource {
        let display_account = account_alias
            .filter(|a| !a.trim().is_empty())
            .unwrap_or(account_id);

        let channel_label = match channel {
            "chat_file" => "聊天文件",
            "chat_video" => "聊天视频",
            "archive" => "归档库",
            other => other,
        };

        let source_label = if account_id == "archive" || account_id.is_empty() {
            channel_label.to_string()
        } else {
            format!("{} · {}", display_account, channel_label)
        };

        ResolvedSource {
            source_account: account_id.to_string(),
            source_channel: channel.to_string(),
            source_label,
            source_contact: None,
            source_chat_name: None,
            source_chat_type: None,
        }
    }
}
