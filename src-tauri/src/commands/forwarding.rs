//! 转发相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::{
    AccountId, ChatId, ForwardFilters, ForwardLog, ForwardMapping, ForwardStrategy, MappingId,
    MappingStatus,
};

use crate::commands::CommandError;
use crate::commands::error::parse_uuid;

/// 列出账号的转发映射。
#[tauri::command]
pub async fn list_forward_mappings(
    app: State<'_, App>,
    account_id: String,
) -> Result<Vec<ForwardMapping>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .forwarding
        .list_mappings(account_id)
        .await?)
}

/// 创建转发映射。
#[tauri::command]
pub async fn forward_create(
    app: State<'_, App>,
    account_id: String,
    source_chat_id: i64,
    target_chat_ids: Vec<i64>,
    strategy: ForwardStrategy,
    filters: ForwardFilters,
) -> Result<ForwardMapping, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .forwarding
        .create_mapping(
            account_id,
            ChatId(source_chat_id),
            target_chat_ids.into_iter().map(ChatId).collect(),
            strategy,
            filters,
        )
        .await?)
}

/// 更新转发映射。
#[tauri::command]
pub async fn forward_update(
    app: State<'_, App>,
    mapping_id: String,
    source_chat_id: i64,
    target_chat_ids: Vec<i64>,
    strategy: ForwardStrategy,
    filters: ForwardFilters,
) -> Result<ForwardMapping, CommandError> {
    let mapping_id = MappingId(parse_uuid(&mapping_id, "mappingId")?);
    Ok(app
        .context()
        .services
        .forwarding
        .update_mapping(
            mapping_id,
            ChatId(source_chat_id),
            target_chat_ids.into_iter().map(ChatId).collect(),
            strategy,
            filters,
        )
        .await?)
}

/// 启用或暂停映射。
#[tauri::command]
pub async fn forward_set_status(
    app: State<'_, App>,
    mapping_id: String,
    status: MappingStatus,
) -> Result<ForwardMapping, CommandError> {
    let mapping_id = MappingId(parse_uuid(&mapping_id, "mappingId")?);
    Ok(app
        .context()
        .services
        .forwarding
        .set_status(mapping_id, status)
        .await?)
}

/// 删除映射。
#[tauri::command]
pub async fn forward_delete(app: State<'_, App>, mapping_id: String) -> Result<bool, CommandError> {
    let mapping_id = MappingId(parse_uuid(&mapping_id, "mappingId")?);
    Ok(app
        .context()
        .services
        .forwarding
        .delete_mapping(mapping_id)
        .await?)
}

/// 读取映射的最近转发记录。
#[tauri::command]
pub async fn forward_logs(
    app: State<'_, App>,
    mapping_id: String,
    limit: Option<u32>,
) -> Result<Vec<ForwardLog>, CommandError> {
    let mapping_id = MappingId(parse_uuid(&mapping_id, "mappingId")?);
    Ok(app
        .context()
        .services
        .forwarding
        .list_logs(mapping_id, limit.unwrap_or(50))
        .await?)
}
