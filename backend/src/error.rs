use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct ApiErrorBody {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    BadRequest(String),

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    #[error("{message}")]
    Unprocessable {
        message: String,
        details: Option<Value>,
    },

    #[error("数据库操作失败: {0}")]
    Database(#[from] sqlx::Error),

    #[error("缓存服务异常: {0}")]
    Redis(#[from] redis::RedisError),

    #[error("系统内部错误: {0}")]
    Internal(String),
}

impl ApiError {
    pub fn unprocessable(message: impl Into<String>, details: Option<Value>) -> Self {
        Self::Unprocessable {
            message: message.into(),
            details,
        }
    }

    pub fn status_and_code(&self) -> (StatusCode, &'static str, String, Option<Value>) {
        match self {
            ApiError::BadRequest(msg) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", msg.clone(), None),
            ApiError::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED", msg.clone(), None),
            ApiError::Forbidden(msg) => (StatusCode::FORBIDDEN, "FORBIDDEN", msg.clone(), None),
            ApiError::NotFound(msg) => (StatusCode::NOT_FOUND, "NOT_FOUND", msg.clone(), None),
            ApiError::Conflict(msg) => (StatusCode::CONFLICT, "CONFLICT", msg.clone(), None),
            ApiError::Unprocessable { message, details } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "UNPROCESSABLE_ENTITY",
                message.clone(),
                details.clone(),
            ),
            ApiError::Database(err) => {
                // Friendly Chinese mapping for common PostgreSQL errors
                if let Some(db_err) = err.as_database_error() {
                    if let Some(code) = db_err.code() {
                        match code.as_ref() {
                            "23505" => {
                                return (
                                    StatusCode::CONFLICT,
                                    "DUPLICATE_KEY",
                                    "数据已存在，请检查编码、工号或登录名是否重复".to_string(),
                                    Some(serde_json::json!({ "db_detail": db_err.message() })),
                                );
                            }
                            "23503" => {
                                return (
                                    StatusCode::CONFLICT,
                                    "FOREIGN_KEY_VIOLATION",
                                    "该记录正被其他数据引用，无法删除或修改".to_string(),
                                    Some(serde_json::json!({ "db_detail": db_err.message() })),
                                );
                            }
                            "22P02" => {
                                return (
                                    StatusCode::BAD_REQUEST,
                                    "INVALID_INPUT",
                                    "输入的数据格式不正确（例如 ID 或日期格式错误）".to_string(),
                                    None,
                                );
                            }
                            _ => {}
                        }
                    }
                }
                tracing::error!("Database error: {:?}", err);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "DATABASE_ERROR",
                    "数据库处理失败，请稍后重试或联系系统管理员".to_string(),
                    None,
                )
            }
            ApiError::Redis(err) => {
                tracing::error!("Redis error: {:?}", err);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "CACHE_ERROR",
                    "会话缓存服务暂时不可用，请确认 Redis 服务运行正常".to_string(),
                    None,
                )
            }
            ApiError::Internal(msg) => {
                tracing::error!("Internal error: {}", msg);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    msg.clone(),
                    None,
                )
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message, details) = self.status_and_code();
        (status, Json(ApiErrorBody { code, message, details })).into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
