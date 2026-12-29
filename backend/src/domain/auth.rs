use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountSet {
    Prod,
    Demo,
}

impl AccountSet {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountSet::Prod => "prod",
            AccountSet::Demo => "demo",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            AccountSet::Prod => "正式账套",
            AccountSet::Demo => "非正式演示账套",
        }
    }

    pub fn parse_strict(s: &str) -> ApiResult<Self> {
        match s.trim().to_lowercase().as_str() {
            "prod" => Ok(AccountSet::Prod),
            "demo" => Ok(AccountSet::Demo),
            _ => Err(ApiError::BadRequest(
                "无效的账套标识，仅允许 prod（正式账套）或 demo（非正式演示账套）".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub username: String,
    pub real_name: String,
    pub account_set: AccountSet,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
}

pub fn hash_password(plain: &str) -> ApiResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(plain.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| ApiError::Internal(format!("密码哈希生成失败: {}", e)))
}

pub fn verify_password(plain: &str, hash: &str) -> bool {
    let Ok(parsed_hash) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed_hash)
        .is_ok()
}

pub fn issue_jwt(
    secret: &str,
    expire_hours: i64,
    user_id: Uuid,
    username: &str,
    real_name: &str,
    account_set: AccountSet,
) -> ApiResult<(String, Claims)> {
    let now = Utc::now();
    let exp = now + Duration::hours(expire_hours);
    let claims = Claims {
        sub: user_id,
        username: username.to_string(),
        real_name: real_name.to_string(),
        account_set,
        jti: Uuid::new_v4().to_string(),
        iat: now.timestamp(),
        exp: exp.timestamp(),
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| ApiError::Internal(format!("签发登录令牌失败: {}", e)))?;

    Ok((token, claims))
}

pub fn decode_jwt(secret: &str, token: &str) -> ApiResult<Claims> {
    let validation = Validation::default();
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map(|data| data.claims)
    .map_err(|_| ApiError::Unauthorized("登录状态已过期或令牌无效，请重新登录".to_string()))
}
