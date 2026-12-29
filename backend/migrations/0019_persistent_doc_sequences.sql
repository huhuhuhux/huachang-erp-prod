-- 0019: 持久化原子单据流水号表（根治 Redis 重启/淘汰导致单号撞号 409）
CREATE TABLE IF NOT EXISTS doc_no_sequences (
  seq_key VARCHAR(80) PRIMARY KEY,
  last_seq BIGINT NOT NULL DEFAULT 0,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
