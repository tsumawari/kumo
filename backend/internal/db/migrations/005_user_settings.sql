-- Unified per-user settings synced across all devices (desktop + Android).
-- Consolidates prompts/persona, rolling context window, daily auto-sync date,
-- LLM generation parameters, and all 10 gate & priority tuning weights.
CREATE TABLE IF NOT EXISTS user_settings (
    user_id               BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    description           TEXT NOT NULL DEFAULT '',
    system_prompt_extra   TEXT NOT NULL DEFAULT '',
    context_past_days     INTEGER NOT NULL DEFAULT 3 CHECK (context_past_days BETWEEN 1 AND 30),
    context_future_days   INTEGER NOT NULL DEFAULT 14 CHECK (context_future_days BETWEEN 1 AND 90),
    auto_sync_on_open     BOOLEAN NOT NULL DEFAULT TRUE,
    last_auto_sync_date   TEXT NOT NULL DEFAULT '',
    temperature           DOUBLE PRECISION NOT NULL DEFAULT 0.4 CHECK (temperature >= 0.0 AND temperature <= 2.0),
    max_tokens            INTEGER NOT NULL DEFAULT 1024 CHECK (max_tokens BETWEEN 128 AND 8192),
    importance_weight     DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    time_of_work_weight   DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    deadline_weight       DOUBLE PRECISION NOT NULL DEFAULT 0.25,
    thresh_work           DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    importance_exponent   DOUBLE PRECISION NOT NULL DEFAULT 1.5,
    pressure_component    DOUBLE PRECISION NOT NULL DEFAULT 1.2,
    deadline_buffer       DOUBLE PRECISION NOT NULL DEFAULT 1.0 CHECK (deadline_buffer > 0),
    enjoyment_weight      DOUBLE PRECISION NOT NULL DEFAULT 1.2,
    slack_deadline_weight DOUBLE PRECISION NOT NULL DEFAULT 3.0,
    deadline_cap          DOUBLE PRECISION NOT NULL DEFAULT 168.0 CHECK (deadline_cap > 0),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Losslessly migrate any existing per-user weight overrides from legacy `user_weights`.
INSERT INTO user_settings (
    user_id,
    importance_weight, time_of_work_weight, deadline_weight, thresh_work,
    importance_exponent, pressure_component, deadline_buffer,
    enjoyment_weight, slack_deadline_weight, deadline_cap, updated_at
)
SELECT
    user_id,
    importance_weight, time_of_work_weight, deadline_weight, thresh_work,
    importance_exponent, pressure_component, deadline_buffer,
    enjoyment_weight, slack_deadline_weight, deadline_cap, updated_at
FROM user_weights
ON CONFLICT (user_id) DO NOTHING;
