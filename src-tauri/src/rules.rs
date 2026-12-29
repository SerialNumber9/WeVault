use crate::db::Database;
use crate::models::{FileRecord, FileRule, RuleApplySummary};

pub fn default_rules() -> Vec<FileRule> {
    vec![
        FileRule {
            id: "rule_finance".to_string(),
            name: "财务与发票自动归类".to_string(),
            enabled: true,
            name_keywords: vec![
                "发票".into(),
                "报销".into(),
                "对账".into(),
                "财务".into(),
                "税".into(),
                "invoice".into(),
                "receipt".into(),
            ],
            extensions: vec![],
            assign_source_label: Some("财务/发票".to_string()),
            assign_tags: vec!["财务".into(), "发票".into()],
        },
        FileRule {
            id: "rule_contract".to_string(),
            name: "合同与法务协议".to_string(),
            enabled: true,
            name_keywords: vec![
                "合同".into(),
                "协议".into(),
                "nda".into(),
                "报价".into(),
                "授权书".into(),
                "contract".into(),
            ],
            extensions: vec![],
            assign_source_label: Some("法务/合同".to_string()),
            assign_tags: vec!["合同".into()],
        },
        FileRule {
            id: "rule_hr".to_string(),
            name: "简历与人事资料".to_string(),
            enabled: true,
            name_keywords: vec![
                "简历".into(),
                "resume".into(),
                "offer".into(),
                "入职".into(),
                "面试".into(),
            ],
            extensions: vec![],
            assign_source_label: Some("招聘/人事".to_string()),
            assign_tags: vec!["招聘".into()],
        },
        FileRule {
            id: "rule_slides".to_string(),
            name: "方案与汇报演示稿".to_string(),
            enabled: true,
            name_keywords: vec!["方案".into(), "汇报".into(), "总结".into(), "周报".into()],
            extensions: vec!["ppt".into(), "pptx".into()],
            assign_source_label: None,
            assign_tags: vec!["演示方案".into()],
        },
    ]
}

/// Evaluates all enabled rules against a single file record.
/// Returns `(new_source_label, merged_tags)` if anything changed.
pub fn evaluate_rules_for_file(
    file: &FileRecord,
    rules: &[FileRule],
) -> Option<(Option<String>, Vec<String>)> {
    let lower_name = file.file_name.to_ascii_lowercase();
    let lower_ext = file.extension.to_ascii_lowercase();

    let mut matched = false;
    let mut merged_tags = file.tags.clone();
    let mut assigned_label: Option<String> = None;

    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let has_kw = !rule.name_keywords.is_empty();
        let has_ext = !rule.extensions.is_empty();
        if !has_kw && !has_ext {
            continue;
        }

        let kw_match = if has_kw {
            rule.name_keywords
                .iter()
                .filter(|k| !k.trim().is_empty())
                .any(|k| lower_name.contains(&k.trim().to_ascii_lowercase()))
        } else {
            false
        };

        let ext_match = if has_ext {
            rule.extensions
                .iter()
                .filter(|e| !e.trim().is_empty())
                .any(|e| lower_ext == e.trim().trim_start_matches('.').to_ascii_lowercase())
        } else {
            false
        };

        if kw_match || ext_match {
            matched = true;
            for tag in &rule.assign_tags {
                let t = tag.trim().to_string();
                if !t.is_empty() && !merged_tags.contains(&t) {
                    merged_tags.push(t);
                }
            }
            if assigned_label.is_none() {
                if let Some(ref lbl) = rule.assign_source_label {
                    let trimmed = lbl.trim();
                    if !trimmed.is_empty() {
                        // Only overwrite default generic source labels (do not clobber user's manual custom label if already set to same)
                        if file.source_label != trimmed {
                            assigned_label = Some(trimmed.to_string());
                        }
                    }
                }
            }
        }
    }

    if !matched {
        return None;
    }

    let tags_changed = merged_tags != file.tags;
    if tags_changed || assigned_label.is_some() {
        Some((assigned_label, merged_tags))
    } else {
        None
    }
}

pub fn apply_rules_to_all_files(db: &Database, rules: &[FileRule]) -> Result<RuleApplySummary, String> {
    let active = db.list_all_active_files()?;
    let mut matched_files = 0usize;
    let mut updated_files = 0usize;

    for file in &active {
        if let Some((new_label, new_tags)) = evaluate_rules_for_file(file, rules) {
            matched_files += 1;
            db.update_file_metadata(file.id, new_label, Some(new_tags))?;
            updated_files += 1;
        }
    }

    Ok(RuleApplySummary {
        matched_files,
        updated_files,
    })
}
