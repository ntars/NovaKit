// SPDX-License-Identifier: Apache-2.0

use super::*;
use novakit_core::fs::safe_fs::RealFs;

fn temp_fs(name: &str) -> (RealFs, std::path::PathBuf) {
    let root = std::env::temp_dir()
        .join("novakit-clipboard-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("建临时目录");
    let fs = RealFs::new(
        root.clone(),
        root.join("tmp"),
        root.join("trash"),
        16 * 1024 * 1024,
    );
    let path = root.join(STORE_FILE);
    (fs, path)
}

#[test]
fn test_push_dedupes_and_counts_hits() {
    let mut store = ClipStore::default();
    push(&mut store, "hello", 200, 1_000).expect("首条");
    push(&mut store, "world", 200, 2_000).expect("第二条");
    let again = push(&mut store, "hello", 200, 3_000).expect("重复复制");

    assert_eq!(store.items.len(), 2, "同文本不该产生第二行");
    assert_eq!(store.items[0].text, "hello", "重复项要前移到最前");
    assert_eq!(again.hits, 2, "hits 要自增");
    assert_eq!(again.created_at, 3_000, "时间要刷新");
}

#[test]
fn test_prune_keeps_only_limit_unpinned() {
    let mut store = ClipStore::default();
    for index in 0..20u32 {
        push(&mut store, &format!("条目 {index}"), 5, u64::from(index)).expect("push");
    }
    assert_eq!(store.items.len(), 5, "上限 5 必须裁到 5 条");
    assert_eq!(store.items[0].text, "条目 19", "最新的在最前");
    assert_eq!(store.items[4].text, "条目 15", "留下的应是最新 5 条");
}

#[test]
fn test_pinned_survive_prune_even_over_limit() {
    let mut store = ClipStore::default();
    for index in 0..3u32 {
        let item = push(&mut store, &format!("钉住 {index}"), 2, u64::from(index)).expect("push");
        set_pinned(&mut store, &item.id, true).expect("钉住");
    }
    for index in 0..10u32 {
        push(
            &mut store,
            &format!("临时 {index}"),
            2,
            100 + u64::from(index),
        )
        .expect("push");
    }
    let pinned = store.items.iter().filter(|item| item.pinned).count();
    let unpinned = store.items.iter().filter(|item| !item.pinned).count();
    assert_eq!(pinned, 3, "钉住的 3 条一条都不能被挤出");
    assert_eq!(unpinned, 2, "未钉住的按上限 2 保留");
    assert_eq!(store.items.len(), 5);
}

#[test]
fn test_limit_zero_keeps_only_pinned() {
    let mut store = ClipStore::default();
    let item = push(&mut store, "钉住", 200, 1).expect("push");
    push(&mut store, "临时", 200, 2).expect("push");
    set_pinned(&mut store, &item.id, true).expect("钉住");

    // 设置改成 0：未钉住的全部下岗，钉住的照留。
    assert_eq!(prune(&mut store, 0), 1, "只该裁掉未钉住的那条");
    assert_eq!(store.items.len(), 1);
    assert_eq!(store.items[0].text, "钉住");

    // 上限 0 时再来的新条目也不留。
    push(&mut store, "又来一条", 0, 3).expect("push");
    assert_eq!(store.items.len(), 1, "上限 0 不留未钉住条目");
    assert_eq!(store.items[0].text, "钉住");
}

#[test]
fn test_persist_twenty_items_survive_reload() {
    let (fs, path) = temp_fs("persist");
    let mut store = ClipStore::default();
    for index in 0..20u32 {
        push(&mut store, &format!("第 {index} 条"), 200, u64::from(index)).expect("push");
    }
    let target_id = store.items[3].id.clone();
    set_pinned(&mut store, &target_id, true).expect("钉住");
    save(&fs, &path, &store).expect("落盘");

    // 模拟重启：全新 load。
    let reloaded = load(&fs, &path).expect("重新读取");
    assert_eq!(reloaded.items.len(), 20, "重启后 20 条必须还在");
    assert_eq!(reloaded, store, "内容要逐字段一致");
    assert_eq!(reloaded.version, STORE_VERSION);
    assert!(
        reloaded.items.iter().any(|item| item.pinned),
        "钉住状态要活过重启"
    );
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn test_load_without_file_is_empty_store() {
    let (fs, path) = temp_fs("absent");
    let store = load(&fs, &path).expect("没有文件不算错误");
    assert!(store.items.is_empty());
    assert_eq!(store.version, STORE_VERSION);
}

#[test]
fn test_load_rejects_corrupted_file() {
    let (fs, path) = temp_fs("corrupt");
    std::fs::write(&path, b"{ not json").expect("写坏文件");
    let error = load(&fs, &path).expect_err("坏文件不能静默当成空");
    assert_eq!(error.code, 1001);
    assert!(error.message.contains("损坏"), "{}", error.message);
}

#[test]
fn test_search_is_case_insensitive_and_pinned_first() {
    let mut store = ClipStore::default();
    push(&mut store, "Hello World", 200, 1).expect("push");
    push(&mut store, "hello rust", 200, 2).expect("push");
    push(&mut store, "无关条目", 200, 3).expect("push");
    let pinned = push(&mut store, "hello pinned", 200, 4).expect("push");
    set_pinned(&mut store, &pinned.id, true).expect("钉住");

    let hits = search(&store, "HELLO");
    assert_eq!(hits.len(), 3, "三处 hello 都要命中");
    assert_eq!(hits[0].text, "hello pinned", "钉住的排最前");
    assert!(
        hits.iter()
            .all(|hit| hit.text.to_lowercase().contains("hello"))
    );
    assert_eq!(search(&store, "  ").len(), 4, "空查询返回全部");
    assert!(search(&store, "不存在").is_empty());
}

#[test]
fn test_preview_flattens_and_truncates_by_chars() {
    let flat = preview("第一行\n第二行\t带制表");
    assert!(
        !flat.contains('\n') && !flat.contains('\t'),
        "预览不能带换行"
    );
    let long = "中".repeat(MAX_PREVIEW_CHARS + 10);
    let cut = preview(&long);
    assert_eq!(cut.chars().count(), MAX_PREVIEW_CHARS + 1, "截断后加省略号");
    assert!(cut.ends_with('…'));
}

#[test]
fn test_invalid_text_is_1001() {
    let mut store = ClipStore::default();
    for bad in ["", "   ", "\n\t "] {
        let error = push(&mut store, bad, 200, 1).expect_err("空白不能入历史");
        assert_eq!(error.code, 1001);
    }
    let huge = "a".repeat(MAX_TEXT_BYTES + 1);
    let error = push(&mut store, &huge, 200, 1).expect_err("超长要拒");
    assert_eq!(error.code, 1001);
    assert!(error.message.contains("超过单条上限"), "{}", error.message);
    assert!(store.items.is_empty(), "报错时不能留下半条记录");
}

#[test]
fn test_clear_can_keep_pinned_and_set_pinned_validates_id() {
    let mut store = ClipStore::default();
    let pinned = push(&mut store, "留着", 200, 1).expect("push");
    push(&mut store, "删掉", 200, 2).expect("push");
    set_pinned(&mut store, &pinned.id, true).expect("钉住");

    assert_eq!(clear(&mut store, true), 1, "只清未钉住的一条");
    assert_eq!(store.items.len(), 1);
    assert_eq!(clear(&mut store, false), 1, "再全清");
    assert!(store.items.is_empty());

    let error = set_pinned(&mut store, "nope", true).expect_err("未知 id 要报错");
    assert_eq!(error.code, 1001);
}

#[test]
fn test_digest_is_stable_and_content_addressed() {
    assert_eq!(digest("nova"), digest("nova"), "同文本必须同 id");
    assert_ne!(digest("nova"), digest("novA"), "大小写不同即不同条");
    assert_eq!(digest("nova").len(), 16, "id 固定 16 位十六进制");
}
