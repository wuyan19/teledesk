//! 手机号规范化。
//!
//! 账号表以手机号作为唯一索引键（`idx_accounts_phone`）。同一个号码的不同写法
//! （`+8613800000000`、`8613800000000`、`138 0000 0000`）必须先归一，否则会被
//! 当成多个账号，既影响登录去重，也让用户无法重新授权。

use crate::DomainError;

/// 把用户输入归一化为 E.164 形式（带 `+` 与国家码）。
///
/// 规则：
/// 1. 去掉空格、制表符、`-`、`(`、`)`、`.`；
/// 2. `00` 前缀改写为 `+`（国际拨号前缀）；
/// 3. 不带 `+` 的纯数字：11 位且以 `1` 开头按中国大陆手机号补 `+86`，
///    其余长度 ≥ 11 的视为已含国家码，前面补 `+`；
/// 4. 校验：`+` 后为 8–15 位数字，且首位不为 `0`。
///
/// # Errors
///
/// 输入为空、含非法字符、缺国家码或位数不合法时返回 [`DomainError::Validation`]。
pub fn normalize_phone(input: &str) -> Result<String, DomainError> {
    let cleaned: String = input
        .trim()
        .chars()
        .filter(|ch| !matches!(ch, ' ' | '\t' | '\u{00a0}' | '-' | '(' | ')' | '.'))
        .collect();

    if cleaned.is_empty() {
        return Err(DomainError::Validation("手机号不能为空".to_owned()));
    }

    let candidate = if let Some(rest) = cleaned.strip_prefix("00") {
        format!("+{rest}")
    } else if cleaned.starts_with('+') {
        cleaned.clone()
    } else if !cleaned.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(DomainError::Validation(format!(
            "手机号含非法字符: {input}"
        )));
    } else if cleaned.len() == 11 && cleaned.starts_with('1') {
        format!("+86{cleaned}")
    } else if cleaned.len() >= 11 {
        format!("+{cleaned}")
    } else {
        return Err(DomainError::Validation(format!(
            "手机号缺少国家码（例如 +8613800000000）: {input}"
        )));
    };

    let digits = candidate.strip_prefix('+').unwrap_or_default();
    let valid = (8..=15).contains(&digits.len())
        && digits.chars().all(|ch| ch.is_ascii_digit())
        && !digits.starts_with('0');

    if !valid {
        return Err(DomainError::Validation(format!(
            "手机号格式不合法（需 8–15 位数字且带国家码）: {input}"
        )));
    }

    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_separators_and_keeps_country_code() {
        assert_eq!(
            normalize_phone(" +86 138-0000-0000 ").expect("应可归一"),
            "+8613800000000"
        );
        assert_eq!(
            normalize_phone("+1 (555) 010-9999").expect("应可归一"),
            "+15550109999"
        );
    }

    #[test]
    fn rewrites_international_prefix() {
        assert_eq!(
            normalize_phone("008613800000000").expect("应可归一"),
            "+8613800000000"
        );
    }

    #[test]
    fn infers_mainland_mobile_country_code() {
        assert_eq!(
            normalize_phone("13800000000").expect("应可归一"),
            "+8613800000000"
        );
    }

    #[test]
    fn accepts_number_without_plus_but_with_country_code() {
        assert_eq!(
            normalize_phone("8613800000000").expect("应可归一"),
            "+8613800000000"
        );
    }

    #[test]
    fn rejects_empty_and_incomplete_numbers() {
        assert!(normalize_phone("   ").is_err());
        assert!(normalize_phone("12345").is_err());
        assert!(normalize_phone("+0123456789").is_err());
        assert!(normalize_phone("+86abc").is_err());
    }
}
