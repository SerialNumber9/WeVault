use crate::archiver::{
    build_archive_destination, execute_archive, export_files_csv, preview_overdue_archive,
    rollback_batch,
};
use crate::db::Database;
use crate::dedup::{cleanup_duplicates, find_duplicates};
use crate::detector::{discover_accounts_under_root, parse_xwechat_ini_path};
use crate::extractor::{build_file_preview, extract_text_for_index};
use crate::models::{AppSettings, FileCategory, SearchFilter};
use crate::quarantine::restore_quarantined_files;
use crate::rules::{apply_rules_to_all_files, default_rules};
use crate::scanner::scan_accounts_and_archive;
use crate::scheduler::is_auto_archive_due;
use encoding_rs::GB18030;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn write_zip_file(path: &Path, entries: &[(&str, &str)]) {
    let f = File::create(path).unwrap();
    let mut zip = ZipWriter::new(f);
    let opts = SimpleFileOptions::default();
    for (name, body) in entries {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

fn create_mock_wechat_4x(root: &Path) -> std::path::PathBuf {
    let xwechat = root.join("xwechat_files");
    let acc = xwechat.join("wxid_work_001");
    let file_dir = acc.join("msg").join("file").join("2026-01");
    let video_dir = acc.join("msg").join("video").join("2026-01");
    let db_dir = acc.join("db_storage");

    fs::create_dir_all(&file_dir).unwrap();
    fs::create_dir_all(&video_dir).unwrap();
    fs::create_dir_all(&db_dir).unwrap();
    fs::create_dir_all(xwechat.join("All Users")).unwrap();

    // Critical DB file that must NEVER be touched
    fs::write(db_dir.join("message_0.db"), b"DO_NOT_TOUCH_DB").unwrap();

    // Chat documents & duplicate
    let (gbk_bytes, _, _) = GB18030.encode("2026年度技术合作保密条款，甲方应按期支付服务费。");
    fs::write(file_dir.join("项目备忘.txt"), &gbk_bytes).unwrap();
    fs::write(file_dir.join("项目备忘(1).txt"), &gbk_bytes).unwrap();

    // Real DOCX containing Chinese text (filename does NOT mention "量子架构")
    write_zip_file(
        &file_dir.join("2026合同定稿.docx"),
        &[(
            "word/document.xml",
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>本协议涉及量子架构核心研发交付清单</w:t></w:r></w:p></w:body></w:document>"#,
        )],
    );

    // Real XLSX containing Chinese text
    write_zip_file(
        &file_dir.join("差旅发票汇总.xlsx"),
        &[(
            "xl/sharedStrings.xml",
            r#"<sst><si><t>北京差旅高铁票</t></si><si><t>住宿报销明细</t></si></sst>"#,
        )],
    );

    // Real PPTX containing Chinese text
    write_zip_file(
        &file_dir.join("Q4复盘.pptx"),
        &[(
            "ppt/slides/slide1.xml",
            r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:t>季度增长目标达成率128%</a:t></p:sld>"#,
        )],
    );

    // Chat video + cover thumbnail (thumbnail must be ignored)
    fs::write(video_dir.join("demo.mp4"), b"MP4_VIDEO_BYTES_ABC").unwrap();
    fs::write(video_dir.join("demo.jpg"), b"THUMB_SHOULD_BE_SKIPPED").unwrap();

    xwechat
}

#[test]
fn test_parse_xwechat_ini_variants() {
    let docs = Path::new(r"C:\Users\Alice\Documents");
    let p1 = parse_xwechat_ini_path("MyDocument:", Some(docs)).unwrap();
    assert_eq!(p1, docs.join("xwechat_files"));

    let p2 = parse_xwechat_ini_path("D:\\WeChatData", Some(docs)).unwrap();
    assert!(p2.to_string_lossy().ends_with("xwechat_files"));
}

#[test]
fn test_ooxml_and_gbk_extraction_and_preview() {
    let tmp = TempDir::new().unwrap();
    let xwechat = create_mock_wechat_4x(tmp.path());
    let file_dir = xwechat.join("wxid_work_001").join("msg").join("file").join("2026-01");

    let gbk_text = extract_text_for_index(&file_dir.join("项目备忘.txt"), "txt", 1000).unwrap();
    assert!(gbk_text.contains("技术合作保密条款"));

    let docx_text = extract_text_for_index(&file_dir.join("2026合同定稿.docx"), "docx", 1000).unwrap();
    assert!(docx_text.contains("量子架构核心研发"));

    let xlsx_text = extract_text_for_index(&file_dir.join("差旅发票汇总.xlsx"), "xlsx", 1000).unwrap();
    assert!(xlsx_text.contains("高铁票") && xlsx_text.contains("住宿报销"));

    let pptx_text = extract_text_for_index(&file_dir.join("Q4复盘.pptx"), "pptx", 1000).unwrap();
    assert!(pptx_text.contains("128%"));

    let (kind, preview, _) = build_file_preview(&file_dir.join("2026合同定稿.docx"), "docx", None);
    assert_eq!(kind, "text");
    assert!(preview.unwrap().contains("量子架构"));
}

#[test]
fn test_scheduler_due_logic() {
    let mut settings = AppSettings::default_with_dirs("D:\\Vault".into(), "D:\\Vault\\.q".into());
    let now = 1_770_000_000i64;

    settings.auto_archive_schedule = "off".into();
    assert!(!is_auto_archive_due(&settings, None, now, 21));

    settings.auto_archive_schedule = "every_6h".into();
    assert!(is_auto_archive_due(&settings, None, now, 10));
    assert!(!is_auto_archive_due(&settings, Some(now - 3600), now, 10));
    assert!(is_auto_archive_due(&settings, Some(now - 7 * 3600), now, 10));

    settings.auto_archive_schedule = "daily".into();
    settings.auto_archive_hour = 21;
    assert!(!is_auto_archive_due(&settings, None, now, 20));
    assert!(is_auto_archive_due(&settings, None, now, 21));
    assert!(!is_auto_archive_due(&settings, Some(now - 3600), now, 21));
    assert!(is_auto_archive_due(&settings, Some(now - 24 * 3600), now, 21));
}

#[test]
fn test_full_pipeline_fts5_rules_archive_cleanup_manifest_rollback_dedup_and_quarantine() {
    let tmp = TempDir::new().unwrap();
    let xwechat = create_mock_wechat_4x(tmp.path());
    let archive_root = tmp.path().join("WeVaultArchive");
    let quarantine_root = archive_root.join(".wevault_quarantine");
    let db_path = tmp.path().join("wevault.db");

    // 1. Detect WeChat 4.x account
    let mut aliases = HashMap::new();
    aliases.insert("wxid_work_001".to_string(), "工作微信号".to_string());
    let accounts = discover_accounts_under_root(&xwechat, &aliases);
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].version, "4.x");
    assert_eq!(accounts[0].display_name, "工作微信号");

    // 2. Scan with two-stage hashing + FTS5 content indexing + smart auto-rules
    let db = Database::open(&db_path).unwrap();
    let mut settings = AppSettings::default_with_dirs(
        archive_root.to_string_lossy().to_string(),
        quarantine_root.to_string_lossy().to_string(),
    );
    settings.wechat_roots = vec![xwechat.to_string_lossy().to_string()];
    settings.account_aliases = aliases;
    settings.overdue_days = 0;
    settings.include_videos = true;
    settings.enable_content_index = true;
    settings.clean_empty_dirs = true;
    settings.move_mode = "move".to_string();
    settings.duplicate_strategy = "skip_keep_source".to_string();

    let rules = default_rules();
    let scan = scan_accounts_and_archive(&db, &settings, &rules, &accounts, |_| {}).unwrap();
    // 5 chat files + 1 mp4 video (demo.jpg ignored, message_0.db ignored)
    assert_eq!(scan.scanned_wechat_files, 6);
    assert_eq!(scan.hashed_files, 6);
    assert_eq!(scan.content_indexed, 5); // 2 txt + docx + xlsx + pptx
    assert!(scan.rules_applied >= 3); // 合同, 发票, pptx 规则自动生效

    // 3. FTS5 Chinese full-text search (3+ char trigram AND 2-char fallback)
    let fts_docx = db
        .search_files(&SearchFilter {
            query: Some("量子架构".to_string()),
            search_content: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(fts_docx.total, 1);
    assert_eq!(fts_docx.items[0].file_name, "2026合同定稿.docx");
    assert!(fts_docx.items[0]
        .match_snippet
        .as_deref()
        .unwrap_or("")
        .contains("量子架构"));
    // Verify auto-rule tagged it as 合同 & 法务/合同
    assert_eq!(fts_docx.items[0].source_label, "法务/合同");
    assert!(fts_docx.items[0].tags.contains(&"合同".to_string()));

    // Verify filename-only mode does NOT match body-only keyword
    let filename_only = db
        .search_files(&SearchFilter {
            query: Some("量子架构".to_string()),
            search_content: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(filename_only.total, 0);

    // 2-char Chinese content query ("高铁")
    let short_q = db
        .search_files(&SearchFilter {
            query: Some("高铁".to_string()),
            search_content: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(short_q.total, 1);
    assert_eq!(short_q.items[0].file_name, "差旅发票汇总.xlsx");

    // Re-applying rules idempotently should update 0 files
    let reapply = apply_rules_to_all_files(&db, &rules).unwrap();
    assert_eq!(reapply.updated_files, 0);

    // 4. Batch metadata update & CSV export
    let all_res = db.search_files(&SearchFilter::default()).unwrap();
    let batch_ids: Vec<i64> = all_res.items.iter().take(2).map(|f| f.id).collect();
    let updated_cnt = db
        .batch_update_metadata(&batch_ids, None, &["重点核查".to_string()])
        .unwrap();
    assert_eq!(updated_cnt, 2);

    let csv_path = tmp.path().join("export.csv");
    let exported = export_files_csv(&db, &SearchFilter::default(), &csv_path).unwrap();
    assert_eq!(exported, 6);
    let csv_content = fs::read_to_string(&csv_path).unwrap();
    assert!(csv_content.starts_with('\u{FEFF}'));
    assert!(csv_content.contains("2026合同定稿.docx"));

    // 5. Dedup detection & safety lock
    let dup_summary = find_duplicates(&db, "all").unwrap();
    assert_eq!(dup_summary.group_count, 1);
    let keeper = dup_summary.groups[0]
        .items
        .iter()
        .find(|i| i.recommended_keep)
        .unwrap();
    assert_eq!(keeper.file_name, "项目备忘.txt");

    let all_dup_ids: Vec<i64> = dup_summary.groups[0].items.iter().map(|i| i.file_id).collect();
    let blocked = cleanup_duplicates(&db, &settings, &all_dup_ids, "quarantine").unwrap();
    assert_eq!(blocked.processed_count, 0);
    assert_eq!(blocked.failed_count, 2);

    // 6. Overdue archive + empty leaf dir cleanup + portable manifest
    let preview = preview_overdue_archive(&db, &settings, Some(0), None).unwrap();
    assert_eq!(preview.total_candidates, 6);
    assert_eq!(preview.duplicate_count, 1);

    let arch_res = execute_archive(&db, &settings, Some(0), None, None, "manual", |_| {}).unwrap();
    assert_eq!(arch_res.moved_count, 5);
    assert_eq!(arch_res.skipped_duplicate_count, 1);
    assert_eq!(arch_res.failed_count, 0);
    // Portable manifest should exist
    assert!(archive_root.join("wevault_manifest.json").exists());
    // WeChat DB untouched
    assert!(xwechat
        .join("wxid_work_001")
        .join("db_storage")
        .join("message_0.db")
        .exists());
    // Empty video/2026-01 still has demo.jpg so not deleted, while msg/video itself always preserved
    assert!(xwechat.join("wxid_work_001").join("msg").join("file").exists());

    // Dashboard stats check including monthly trend & content count
    let dash = db.get_dashboard_stats(0, true).unwrap();
    assert_eq!(dash.archived_files, 5);
    assert_eq!(dash.wechat_files, 1);
    assert_eq!(dash.content_indexed_files, 5);
    assert!(!dash.monthly_trend.is_empty());

    // 7. Full batch rollback
    let rb = rollback_batch(&db, &arch_res.batch_id).unwrap();
    assert_eq!(rb.restored_count, 5);
    assert_eq!(rb.failed_count, 0);

    // 8. Quarantine redundant duplicate -> restore back from Quarantine Vault
    let dup2 = find_duplicates(&db, "all").unwrap();
    let redundant: Vec<i64> = dup2.groups[0]
        .items
        .iter()
        .filter(|i| !i.recommended_keep)
        .map(|i| i.file_id)
        .collect();
    let q_res = cleanup_duplicates(&db, &settings, &redundant, "quarantine").unwrap();
    assert_eq!(q_res.processed_count, 1);

    let q_list = db.list_quarantined_files().unwrap();
    assert_eq!(q_list.len(), 1);
    assert!(Path::new(&q_list[0].current_path).exists());

    let restore_res = restore_quarantined_files(&db, &[q_list[0].id]).unwrap();
    assert_eq!(restore_res.processed_count, 1);
    assert_eq!(db.list_quarantined_files().unwrap().len(), 0);
    assert_eq!(find_duplicates(&db, "all").unwrap().group_count, 1);
}

#[test]
fn test_build_archive_destination_category_and_month() {
    let root = Path::new(r"D:\Archive");
    let dst = build_archive_destination(root, FileCategory::Document.as_key(), 1767225600, "合同.pdf");
    let s = dst.to_string_lossy();
    assert!(s.contains("文档"));
    assert!(s.ends_with("合同.pdf"));
}

#[test]
fn test_two_stage_quick_hash_for_large_file() {
    use crate::scanner::compute_quick_hash;

    let tmp = TempDir::new().unwrap();
    let mut data = vec![b'A'; 350 * 1024];
    let p1 = tmp.path().join("big1.bin");
    let p2 = tmp.path().join("big2.bin");
    let p3 = tmp.path().join("big3_mid_diff.bin");

    fs::write(&p1, &data).unwrap();
    fs::write(&p2, &data).unwrap();
    data[175 * 1024] = b'Z';
    fs::write(&p3, &data).unwrap();

    let (q1, full1) = compute_quick_hash(&p1, data.len() as u64).unwrap();
    let (q2, full2) = compute_quick_hash(&p2, data.len() as u64).unwrap();
    let (q3, _) = compute_quick_hash(&p3, data.len() as u64).unwrap();

    assert!(full1.is_none());
    assert!(full2.is_none());
    assert_eq!(q1, q2);
    assert_ne!(q1, q3);
}

#[test]
fn test_nested_empty_dir_cleanup_protects_root() {
    use crate::archiver::cleanup_empty_parent_dirs;

    let tmp = TempDir::new().unwrap();
    let file_root = tmp.path().join("msg").join("file");
    let nested = file_root.join("2026-01").join("sub_folder");
    fs::create_dir_all(&nested).unwrap();

    let fake_moved = nested.join("doc.pdf");
    let removed = cleanup_empty_parent_dirs(&[fake_moved]);
    assert_eq!(removed, 2); // sub_folder + 2026-01
    assert!(!nested.exists());
    assert!(!file_root.join("2026-01").exists());
    assert!(file_root.exists()); // Protected `file` root must survive
}

#[test]
fn test_unicode_case_folding_snippet_safety() {
    let tmp = TempDir::new().unwrap();
    let db = Database::open(&tmp.path().join("unicode.db")).unwrap();
    let (id, _, _) = db
        .upsert_scanned_file(
            &crate::db::UpsertFileInput {
                current_path: "C:\\mock\\uni.txt".into(),
                original_path: "C:\\mock\\uni.txt".into(),
                file_name: "uni.txt".into(),
                extension: "txt".into(),
                category: "document".into(),
                size_bytes: 64,
                modified_at: 1767225600,
                created_at: 1767225600,
                location_status: "wechat".into(),
                source_account: "wxid_1".into(),
                source_channel: "chat_file".into(),
                source_label: "测试".into(),
                source_contact: None,
                source_chat_name: None,
                source_chat_type: None,
            },
            1767225600,
        )
        .unwrap();
    // Turkish capital dotted I expands in UTF-8 byte length on `.to_lowercase()`
    db.update_file_content(id, Some("İstanbul İİİ 关键协议条款确认")).unwrap();
    let res = db
        .search_files(&SearchFilter {
            query: Some("关键协议".into()),
            search_content: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(res.total, 1);
    assert!(res.items[0]
        .match_snippet
        .as_deref()
        .unwrap_or("")
        .contains("关键协议"));
}

#[test]
fn test_wecom_detection_and_archive_templates() {
    use crate::archiver::build_archive_destination_with_template;

    let tmp = TempDir::new().unwrap();
    let wxwork = tmp.path().join("WXWork");
    let acc_file = wxwork.join("Data").join("1688850129").join("Cache").join("File").join("2026-12");
    fs::create_dir_all(&acc_file).unwrap();
    fs::write(acc_file.join("工单.xlsx"), b"WECOM_FILE_DATA").unwrap();

    let found = discover_accounts_under_root(&wxwork, &HashMap::new());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].version, "wecom");
    assert!(found[0].display_name.contains("企业微信"));

    let root = Path::new(r"D:\Archive");
    let p_mc = build_archive_destination_with_template(root, "month_category", "document", 1767225600, "工作号", "法务/合同", "a.pdf");
    assert!(p_mc.to_string_lossy().contains("文档"));

    let p_acm = build_archive_destination_with_template(root, "account_category_month", "document", 1767225600, "工作号", "法务/合同", "a.pdf");
    assert!(p_acm.to_string_lossy().contains("工作号"));

    let p_sm = build_archive_destination_with_template(root, "source_month", "document", 1767225600, "工作号", "法务/合同:2026*", "a.pdf");
    assert!(p_sm.to_string_lossy().contains("法务_合同_2026_"));
}

#[test]
fn test_hardlink_zero_loss_dedup_and_physical_identity() {
    use crate::dedup::get_physical_file_id;

    let tmp = TempDir::new().unwrap();
    let xwechat = create_mock_wechat_4x(tmp.path());
    let archive_root = tmp.path().join("Vault");
    let quarantine_root = archive_root.join(".q");
    let db = Database::open(&tmp.path().join("hl.db")).unwrap();

    let accounts = discover_accounts_under_root(&xwechat, &HashMap::new());
    let mut settings = AppSettings::default_with_dirs(
        archive_root.to_string_lossy().to_string(),
        quarantine_root.to_string_lossy().to_string(),
    );
    settings.wechat_roots = vec![xwechat.to_string_lossy().to_string()];

    scan_accounts_and_archive(&db, &settings, &[], &accounts, |_| {}).unwrap();

    let dup_before = find_duplicates(&db, "all").unwrap();
    assert_eq!(dup_before.group_count, 1);
    let keep = dup_before.groups[0].items.iter().find(|i| i.recommended_keep).unwrap();
    let target = dup_before.groups[0].items.iter().find(|i| !i.recommended_keep).unwrap();

    // Initially distinct physical files
    assert_ne!(
        get_physical_file_id(Path::new(&keep.current_path)),
        get_physical_file_id(Path::new(&target.current_path))
    );

    // Execute NTFS hard-link zero-loss dedup
    let hl_res = cleanup_duplicates(&db, &settings, &[target.file_id], "hardlink").unwrap();
    assert_eq!(hl_res.processed_count, 1);
    assert_eq!(hl_res.failed_count, 0);

    // Both paths still exist & readable, and NOW share the exact same physical file ID!
    assert!(Path::new(&keep.current_path).exists());
    assert!(Path::new(&target.current_path).exists());
    assert_eq!(
        get_physical_file_id(Path::new(&keep.current_path)),
        get_physical_file_id(Path::new(&target.current_path))
    );

    // Re-running find_duplicates now reports 0 reclaimable groups!
    let dup_after = find_duplicates(&db, "all").unwrap();
    assert_eq!(dup_after.group_count, 0);
}

#[test]
fn test_safe_cache_cleaner_refuses_core_paths() {
    use crate::cleaner::clean_safe_cache_paths;

    let tmp = TempDir::new().unwrap();
    let fake_db_dir = tmp.path().join("db_storage");
    fs::create_dir_all(&fake_db_dir).unwrap();
    fs::write(fake_db_dir.join("msg.db"), b"CRITICAL").unwrap();

    let res = clean_safe_cache_paths(&[fake_db_dir.to_string_lossy().to_string()]);
    assert_eq!(res.cleaned_files, 0);
    assert_eq!(res.failed_count, 1);
    assert!(fake_db_dir.join("msg.db").exists());
}
