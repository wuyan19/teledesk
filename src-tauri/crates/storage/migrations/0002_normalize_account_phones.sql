-- 归一化 accounts.phone 为 E.164，并消除归一化后产生的重复号码。
--
-- 规则与 teledesk_domain::phone::normalize_phone 保持一致（SQL 中只能覆盖常见写法）：
--   1. 去掉空格、制表符、-、(、)、.；
--   2. 00 前缀改写为 +；
--   3. 不带 + 的 11 位 1 开头号码按中国大陆手机号补 +86，其余长度 ≥ 11 的补 +。
-- 无法识别的历史值保持原样，不会让迁移失败。

DROP TABLE IF EXISTS phone_normalized;

CREATE TEMP TABLE phone_normalized AS
SELECT
    id,
    authorized,
    updated_at,
    CASE
        WHEN cleaned LIKE '00%' THEN '+' || substr(cleaned, 3)
        WHEN cleaned LIKE '+%' THEN cleaned
        WHEN length(cleaned) = 11 AND cleaned LIKE '1%' THEN '+86' || cleaned
        WHEN length(cleaned) >= 11 THEN '+' || cleaned
        ELSE cleaned
    END AS phone
FROM (
    SELECT
        id,
        authorized,
        updated_at,
        replace(
            replace(
                replace(
                    replace(
                        replace(
                            replace(replace(trim(phone), ' ', ''), char(9), ''),
                            '-',
                            ''
                        ),
                        '(',
                        ''
                    ),
                    ')',
                    ''
                ),
                '.',
                ''
            ),
            char(160),
            ''
        ) AS cleaned
    FROM accounts
);

-- 同一规范化号码只保留一条：优先已授权，其次更新时间较新，最后按 id 兜底，
-- 避免两条记录彼此都不满足“更新”条件而导致后面的 UPDATE 撞唯一索引。
DELETE FROM accounts
WHERE id IN (
    SELECT kept.id
    FROM phone_normalized AS kept
    JOIN phone_normalized AS newer
        ON newer.phone = kept.phone
       AND (
            newer.authorized > kept.authorized
         OR (newer.authorized = kept.authorized AND newer.updated_at > kept.updated_at)
         OR (
                newer.authorized = kept.authorized
            AND newer.updated_at = kept.updated_at
            AND newer.id > kept.id
            )
       )
);

UPDATE accounts
SET phone = (
    SELECT phone_normalized.phone
    FROM phone_normalized
    WHERE phone_normalized.id = accounts.id
);

DROP TABLE phone_normalized;
