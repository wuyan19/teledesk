//! 转发用例。转发执行在阶段 4 完成，当前提供映射维护与计划计算。

use std::sync::Arc;

use teledesk_domain::{
    AccountId, DomainError, ForwardMapping, ForwardRepository, MappingId, MappingStatus, Message,
};
use teledesk_forwarding::{ForwardPlan, ForwardPlanner};
use time::OffsetDateTime;

use crate::AppError;

/// 消息转发服务。
pub struct ForwardService {
    mappings: Arc<dyn ForwardRepository>,
    planner: Arc<ForwardPlanner>,
}

impl ForwardService {
    /// 创建服务。
    #[must_use]
    pub fn new(mappings: Arc<dyn ForwardRepository>, planner: Arc<ForwardPlanner>) -> Self {
        Self { mappings, planner }
    }

    /// 列出账号的转发映射。
    pub async fn list_mappings(
        &self,
        account_id: AccountId,
    ) -> Result<Vec<ForwardMapping>, AppError> {
        Ok(self.mappings.list_mappings(account_id).await?)
    }

    /// 创建转发映射。
    pub async fn create_mapping(
        &self,
        mapping: ForwardMapping,
    ) -> Result<ForwardMapping, AppError> {
        if mapping.target_chat_ids.is_empty() {
            return Err(DomainError::Validation("转发映射至少需要一个目标会话".to_owned()).into());
        }
        if mapping.target_chat_ids.contains(&mapping.source_chat_id) {
            return Err(DomainError::Validation("目标会话不能与源会话相同".to_owned()).into());
        }
        self.mappings.save_mapping(&mapping).await?;
        Ok(mapping)
    }

    /// 启用或暂停映射。
    pub async fn set_status(
        &self,
        mapping_id: MappingId,
        status: MappingStatus,
    ) -> Result<ForwardMapping, AppError> {
        let mut mapping = self
            .mappings
            .find_mapping(mapping_id)
            .await?
            .ok_or(AppError::MappingNotFound(mapping_id))?;
        mapping.status = status;
        mapping.updated_at = OffsetDateTime::now_utc();
        self.mappings.save_mapping(&mapping).await?;
        Ok(mapping)
    }

    /// 删除映射。
    pub async fn delete_mapping(&self, mapping_id: MappingId) -> Result<bool, AppError> {
        Ok(self.mappings.delete_mapping(mapping_id).await?)
    }

    /// 计算一条消息的转发计划；真正发送由阶段 4 的执行器负责。
    pub async fn plan(&self, message: &Message) -> Result<Vec<ForwardPlan>, AppError> {
        let mappings = self.mappings.list_mappings(message.account_id).await?;
        Ok(self.planner.plan(message, &mappings))
    }
}
