//! 手机号归一化迁移（0002）的回归测试。
//!
//! 迁移文件只在真实升级时跑一次，这里把它当成可重复执行的脚本来验证行为：
//! 先造出各种历史写法，再执行迁移，检查号码被归一、同号只留一条。

use teledesk_storage::SqliteStorage;

const NORMALIZE: &str = include_str!("../migrations/0002_normalize_account_phones.sql");

async fn storage() -> SqliteStorage {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");
    storage
}

async fn insert(storage: &SqliteStorage, id: &str, phone: &str, authorized: i64, updated_at: i64) {
    sqlx::query(
        "INSERT INTO accounts (id, phone, display_name, status, authorized, created_at, updated_at) \
         VALUES (?, ?, ?, 'offline', ?, ?, ?)",
    )
    .bind(id)
    .bind(phone)
    .bind(phone)
    .bind(authorized)
    .bind(updated_at)
    .bind(updated_at)
    .execute(storage.pool())
    .await
    .expect("插入账号应成功");
}

async fn phones(storage: &SqliteStorage) -> Vec<(String, String, i64)> {
    sqlx::query_as::<_, (String, String, i64)>(
        "SELECT id, phone, authorized FROM accounts ORDER BY phone",
    )
    .fetch_all(storage.pool())
    .await
    .expect("查询账号应成功")
}

#[tokio::test]
async fn normalizes_phone_formats_and_collapses_duplicates() {
    let storage = storage().await;
    // 同一号码的三种写法：带分隔符、国际前缀 00、缺 + 的国内写法。
    insert(&storage, "dash", "+86 138-0000-0001", 0, 1).await;
    insert(&storage, "intl", "008613800000001", 1, 2).await;
    insert(&storage, "local", "13800000002", 0, 3).await;
    insert(&storage, "kept", "+86 138 0000 0001", 1, 4).await;

    sqlx::raw_sql(NORMALIZE)
        .execute(storage.pool())
        .await
        .expect("归一化脚本应可执行");

    let rows = phones(&storage).await;

    assert_eq!(rows.len(), 2, "同号重复记录应被折叠: {rows:?}");
    assert_eq!(rows[0].1, "+8613800000001", "实际结果: {rows:?}");
    assert_eq!(rows[0].0, "kept", "同号应保留已授权/更新的那条");
    assert_eq!(rows[0].2, 1);
    assert_eq!(rows[1].1, "+8613800000002", "缺 + 的国内号码应补 +86");
}

#[tokio::test]
async fn leaves_unrecognized_values_untouched() {
    let storage = storage().await;
    insert(&storage, "short", "12345", 0, 1).await;
    insert(&storage, "keep", "+15550109999", 0, 2).await;

    sqlx::raw_sql(NORMALIZE)
        .execute(storage.pool())
        .await
        .expect("归一化脚本应可执行");

    let rows = phones(&storage).await;

    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].1, "+15550109999");
    assert_eq!(rows[1].1, "12345", "无法识别的历史值应原样保留");
}
