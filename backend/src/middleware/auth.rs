use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::{decode_jwt, AccountSet};
use crate::domain::rbac::{has_any_permission, has_permission, load_user_permissions_from_db};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// 已认证请求上下文（从 JWT 提取，强绑定账套、校验 Redis 黑名单、加载白名单权限）
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub username: String,
    pub real_name: String,
    pub account_set: AccountSet,
    pub jti: String,
    pub exp: i64,
    pub permissions: Vec<String>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

impl AuthUser {
    pub fn pool<'a>(&self, state: &'a AppState) -> &'a PgPool {
        state.pool(self.account_set)
    }

    pub fn require_perm(&self, perm: &str) -> ApiResult<()> {
        if has_permission(&self.permissions, perm) {
            Ok(())
        } else {
            Err(ApiError::Forbidden(format!(
                "权限不足：当前账号缺少操作权限 [{}]，请联系管理员授权",
                perm
            )))
        }
    }

    pub fn require_any_perm(&self, perms: &[&str]) -> ApiResult<()> {
        if has_any_permission(&self.permissions, perms) {
            Ok(())
        } else {
            Err(ApiError::Forbidden(format!(
                "权限不足：需要以下任一权限 [{}]",
                perms.join(" / ")
            )))
        }
    }
}

pub fn extract_client_meta(parts: &Parts) -> (Option<String>, Option<String>) {
    let ip = parts
        .headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(',').next().unwrap_or(s).trim().to_string())
        .or_else(|| {
            parts
                .headers
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
        });

    let user_agent = parts
        .headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    (ip, user_agent)
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| ApiError::Unauthorized("未提供登录令牌，请先登录".to_string()))?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .or_else(|| auth_header.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ApiError::Unauthorized("登录令牌格式无效".to_string()))?;

        let claims = decode_jwt(&state.config.jwt_secret, token)?;

        // 防跨账套串库：若请求头显式携带 X-Account-Set，必须与 JWT 中绑定的账套完全一致
        if let Some(hdr_val) = parts
            .headers
            .get("x-account-set")
            .and_then(|v| v.to_str().ok())
            .filter(|s| !s.trim().is_empty())
        {
            let requested = AccountSet::parse_strict(hdr_val)?;
            if requested != claims.account_set {
                return Err(ApiError::Forbidden(format!(
                    "账套不匹配：当前令牌属于「{}」，禁止跨账套访问「{}」",
                    claims.account_set.display_name(),
                    requested.display_name()
                )));
            }
        }

        // 检查 Redis 登出黑名单
        if state.redis.is_blacklisted(&claims.jti).await? {
            return Err(ApiError::Unauthorized("当前会话已退出登录，请重新登录".to_string()));
        }

        // 严格校验 Redis 会话存在性（踢下线或 Redis 清空后孤儿 JWT 立即失效，返回 401）
        let session = state
            .redis
            .get_session(&claims.jti)
            .await?
            .ok_or_else(|| {
                ApiError::Unauthorized("当前会话已失效或被注销，请重新登录".to_string())
            })?;
        if session.user_id != claims.sub || session.account_set != claims.account_set.as_str() {
            return Err(ApiError::Unauthorized("会话信息异常，请重新登录".to_string()));
        }

        let pool = state.pool(claims.account_set);

        // 确认用户仍存在且未停用
        let active_row: Option<(bool, String)> =
            sqlx::query_as("SELECT is_active, real_name FROM users WHERE id = $1")
                .bind(claims.sub)
                .fetch_optional(pool)
                .await?;

        let (is_active, real_name) = match active_row {
            Some(row) => row,
            None => return Err(ApiError::Unauthorized("用户账号不存在，请重新登录".to_string())),
        };
        if !is_active {
            return Err(ApiError::Forbidden("该账号已被停用，请联系管理员".to_string()));
        }

        // 优先从 Redis 读取白名单权限缓存，未命中则回源 DB 并写入 Redis
        let permissions = match state
            .redis
            .get_user_permissions(claims.account_set, claims.sub)
            .await?
        {
            Some(cached) => cached,
            None => {
                let loaded = load_user_permissions_from_db(pool, claims.sub).await?;
                state
                    .redis
                    .set_user_permissions(claims.account_set, claims.sub, &loaded)
                    .await?;
                loaded
            }
        };

        let (ip, user_agent) = extract_client_meta(parts);

        Ok(AuthUser {
            user_id: claims.sub,
            username: claims.username,
            real_name,
            account_set: claims.account_set,
            jti: claims.jti,
            exp: claims.exp,
            permissions,
            ip,
            user_agent,
        })
    }
}
