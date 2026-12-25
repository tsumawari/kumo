-- Per-user customizable gate & priority list weights (idempotent).
CREATE TABLE IF NOT EXISTS user_weights (
    user_id               BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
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
