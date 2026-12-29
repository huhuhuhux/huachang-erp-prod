use std::env;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub server_host: String,
    pub server_port: u16,
    pub pg_admin_url: String,
    pub pg_base_url: String,
    pub pg_prod_db: String,
    pub pg_demo_db: String,
    pub redis_url: String,
    pub jwt_secret: String,
    pub jwt_expire_hours: i64,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();

        Self {
            server_host: env::var("SERVER_HOST").unwrap_or_else(|_| "127.0.0.1".to_string()),
            server_port: env::var("SERVER_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8080),
            pg_admin_url: env::var("PG_ADMIN_URL")
                .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5432/postgres".to_string()),
            pg_base_url: env::var("PG_BASE_URL")
                .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5432".to_string()),
            pg_prod_db: env::var("PG_PROD_DB").unwrap_or_else(|_| "huachang_erp_prod".to_string()),
            pg_demo_db: env::var("PG_DEMO_DB").unwrap_or_else(|_| "huachang_erp_demo".to_string()),
            redis_url: env::var("REDIS_URL")
                .unwrap_or_else(|_| "redis://127.0.0.1:6379/0".to_string()),
            jwt_secret: env::var("JWT_SECRET").unwrap_or_else(|_| {
                "huachang-medical-gsp-erp-dev-secret-change-in-production-2026".to_string()
            }),
            jwt_expire_hours: env::var("JWT_EXPIRE_HOURS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8),
        }
    }

    pub fn prod_db_url(&self) -> String {
        format!("{}/{}", self.pg_base_url.trim_end_matches('/'), self.pg_prod_db)
    }

    pub fn demo_db_url(&self) -> String {
        format!("{}/{}", self.pg_base_url.trim_end_matches('/'), self.pg_demo_db)
    }
}
