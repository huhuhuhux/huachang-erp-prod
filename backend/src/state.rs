use sqlx::PgPool;

use crate::config::AppConfig;
use crate::db::DbPools;
use crate::domain::auth::AccountSet;
use crate::redis_client::RedisStore;

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub dbs: DbPools,
    pub redis: RedisStore,
}

impl AppState {
    pub fn pool(&self, account_set: AccountSet) -> &PgPool {
        self.dbs.pool_for(account_set)
    }
}
