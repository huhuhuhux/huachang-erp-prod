use axum::{
    extract::{Multipart, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use std::path::{Component, Path as StdPath, PathBuf};
use tokio::fs;
use uuid::Uuid;

use crate::domain::auth::AccountSet;
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

const UPLOAD_ROOT: &str = r"D:\file\hujiawei\huachang-erp\data\uploads";
const MAX_FILE_BYTES: usize = 20 * 1024 * 1024; // 20 MB

#[derive(Debug, Serialize, FromRow)]
pub struct AttachmentRow {
    pub id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub attach_type_code: String,
    pub original_name: String,
    pub mime_type: Option<String>,
    pub file_size: i64,
    pub uploaded_by: Option<Uuid>,
    pub uploaded_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ListAttachmentsQuery {
    pub entity_type: String,
    pub entity_id: Uuid,
}

/// 纯函数：严格防路径穿越校验（拦截 `..`、绝对路径、驱动器前缀、空字节等）
pub fn safe_relative_filename(name: &str) -> ApiResult<String> {
    if name.contains('\0') || name.is_empty() {
        return Err(ApiError::BadRequest("非法文件名".to_string()));
    }
    let p = StdPath::new(name);
    for comp in p.components() {
        match comp {
            Component::Normal(_) => {}
            _ => {
                return Err(ApiError::BadRequest(
                    "安全拦截：检测到非法路径穿越字符".to_string(),
                ));
            }
        }
    }
    let base = p
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ApiError::BadRequest("无法解析文件名".to_string()))?;
    if base.contains('/') || base.contains('\\') || base.contains("..") {
        return Err(ApiError::BadRequest("安全拦截：文件名包含非法字符".to_string()));
    }
    Ok(base.to_string())
}

/// 纯函数：校验目标路径严格落在账套上传目录内
pub fn resolve_upload_path(account_set: AccountSet, stored_name: &str) -> ApiResult<PathBuf> {
    let safe_name = safe_relative_filename(stored_name)?;
    let root = PathBuf::from(UPLOAD_ROOT).join(account_set.as_str());
    let candidate = root.join(&safe_name);
    if candidate.parent() != Some(root.as_path()) {
        return Err(ApiError::Forbidden("安全拦截：禁止越界访问附件目录".to_string()));
    }
    Ok(candidate)
}

fn percent_encode_utf8(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub async fn list_attachments(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<ListAttachmentsQuery>,
) -> ApiResult<Json<Vec<AttachmentRow>>> {
    actor.require_any_perm(&["mdm:license:view", "first_business:product:view", "first_business:supplier:view", "dashboard:view"])?;
    let rows = sqlx::query_as(
        r#"SELECT id, entity_type, entity_id, attach_type_code, original_name, mime_type, file_size,
                  uploaded_by, uploaded_by_name, created_at
           FROM attachments
           WHERE entity_type = $1 AND entity_id = $2
           ORDER BY created_at DESC"#,
    )
    .bind(q.entity_type.trim())
    .bind(q.entity_id)
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows))
}

pub async fn upload_attachment(
    State(state): State<AppState>,
    actor: AuthUser,
    mut multipart: Multipart,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&[
        "mdm:license:manage",
        "first_business:product:manage",
        "first_business:supplier:manage",
        "first_business:customer:manage",
        "first_business:carrier:manage",
    ])?;

    let mut entity_type: Option<String> = None;
    let mut entity_id: Option<Uuid> = None;
    let mut attach_type_code: Option<String> = None;
    let mut file_name: Option<String> = None;
    let mut mime_type: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(format!("解析上传表单失败: {}", e)))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "entity_type" => entity_type = Some(field.text().await.unwrap_or_default().trim().to_string()),
            "entity_id" => {
                let raw = field.text().await.unwrap_or_default();
                entity_id = Some(Uuid::parse_str(raw.trim()).map_err(|_| ApiError::BadRequest("entity_id 格式无效".to_string()))?);
            }
            "attach_type_code" => attach_type_code = Some(field.text().await.unwrap_or_default().trim().to_string()),
            "file" => {
                let raw_name = field.file_name().unwrap_or("upload.bin").to_string();
                let safe = safe_relative_filename(&raw_name)?;
                file_name = Some(safe);
                mime_type = field.content_type().map(|s| s.to_string());
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| ApiError::BadRequest(format!("读取上传文件失败: {}", e)))?;
                if data.len() > MAX_FILE_BYTES {
                    return Err(ApiError::BadRequest("单个附件不能超过 20 MB".to_string()));
                }
                file_bytes = Some(data.to_vec());
            }
            _ => {}
        }
    }

    let entity_type = entity_type.filter(|s| !s.is_empty()).ok_or_else(|| ApiError::BadRequest("缺少 entity_type".to_string()))?;
    let entity_id = entity_id.ok_or_else(|| ApiError::BadRequest("缺少 entity_id".to_string()))?;
    let attach_type_code = attach_type_code.filter(|s| !s.is_empty()).unwrap_or_else(|| "OTHER".to_string());
    let original_name = file_name.ok_or_else(|| ApiError::BadRequest("未检测到上传文件".to_string()))?;
    let bytes = file_bytes.ok_or_else(|| ApiError::BadRequest("文件内容为空".to_string()))?;

    let ext = StdPath::new(&original_name)
        .extension()
        .and_then(|s| s.to_str())
        .filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("bin");
    let id = Uuid::new_v4();
    let stored_name = format!("{}.{}", id, ext);
    let dest_path = resolve_upload_path(actor.account_set, &stored_name)?;

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| ApiError::Internal(format!("创建附件目录失败: {}", e)))?;
    }
    fs::write(&dest_path, &bytes)
        .await
        .map_err(|e| ApiError::Internal(format!("保存附件文件失败: {}", e)))?;

    let file_size = bytes.len() as i64;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO attachments (id, entity_type, entity_id, attach_type_code, original_name, stored_path, mime_type, file_size, uploaded_by, uploaded_by_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
    )
    .bind(id)
    .bind(&entity_type)
    .bind(entity_id)
    .bind(&attach_type_code)
    .bind(&original_name)
    .bind(&stored_name)
    .bind(mime_type.as_deref())
    .bind(file_size)
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "UPLOAD_ATTACHMENT",
        "attachment",
        Some(id.to_string()),
        None,
        Some(json!({
            "entity_type": entity_type,
            "entity_id": entity_id,
            "attach_type_code": attach_type_code,
            "original_name": original_name,
            "file_size": file_size,
            "stored_name": stored_name
        })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "id": id,
        "original_name": original_name,
        "stored_path": dest_path.to_string_lossy(),
        "file_size": file_size,
        "message": "附件上传成功"
    })))
}

pub async fn download_attachment(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    actor.require_any_perm(&["mdm:license:view", "first_business:product:view", "first_business:supplier:view", "dashboard:view"])?;
    let row: Option<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT original_name, stored_path, mime_type FROM attachments WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(actor.pool(&state))
    .await?;

    let (original_name, stored_name, mime) =
        row.ok_or_else(|| ApiError::NotFound("附件记录不存在".to_string()))?;

    let full_path = resolve_upload_path(actor.account_set, &stored_name)?;
    let bytes = fs::read(&full_path)
        .await
        .map_err(|_| ApiError::NotFound("磁盘上未找到该附件文件".to_string()))?;

    let content_type = mime.unwrap_or_else(|| "application/octet-stream".to_string());
    let clean_name = original_name.replace(['\r', '\n', '"'], "_");
    let encoded_name = percent_encode_utf8(&clean_name);
    let ascii_fallback: String = clean_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    let disp = format!(
        "attachment; filename=\"{}\"; filename*=UTF-8''{}",
        ascii_fallback, encoded_name
    );
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_DISPOSITION, disp),
        ],
        bytes,
    )
        .into_response())
}

pub async fn delete_attachment(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&[
        "mdm:license:manage",
        "first_business:product:manage",
        "first_business:supplier:manage",
        "first_business:customer:manage",
        "first_business:carrier:manage",
    ])?;

    let pool = actor.pool(&state);
    let row: Option<(String, String)> = sqlx::query_as("SELECT original_name, stored_path FROM attachments WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let (original_name, stored_name) =
        row.ok_or_else(|| ApiError::NotFound("附件不存在".to_string()))?;

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM attachments WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(
        &mut tx,
        &actor,
        "DELETE_ATTACHMENT",
        "attachment",
        Some(id.to_string()),
        Some(json!({ "original_name": original_name })),
        None,
    )
    .await?;
    tx.commit().await?;

    if let Ok(full_path) = resolve_upload_path(actor.account_set, &stored_name) {
        let _ = fs::remove_file(full_path).await;
    }

    Ok(Json(json!({ "message": "附件已删除" })))
}
