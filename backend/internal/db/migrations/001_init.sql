-- Initial PostgreSQL schema for Kumo: users, tasks, and calendar_events.

CREATE TABLE IF NOT EXISTS users (
    id         BIGSERIAL PRIMARY KEY,
    name       TEXT NOT NULL,
    email      TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS tasks (
    id                BIGSERIAL PRIMARY KEY,
    user_id           BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title             TEXT NOT NULL,
    description       TEXT NOT NULL DEFAULT '',
    category          TEXT NOT NULL DEFAULT '',
    deadline          TIMESTAMPTZ NOT NULL,
    enjoyment         SMALLINT NOT NULL CHECK (enjoyment BETWEEN 1 AND 10),
    priority          SMALLINT NOT NULL CHECK (priority BETWEEN 1 AND 10),
    work_time_hours   DOUBLE PRECISION NOT NULL CHECK (work_time_hours > 0),
    finished          BOOLEAN NOT NULL DEFAULT FALSE,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_tasks_user_deadline ON tasks (user_id, deadline);

CREATE TABLE IF NOT EXISTS calendar_events (
    id         BIGSERIAL PRIMARY KEY,
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title      TEXT NOT NULL,
    category   TEXT NOT NULL DEFAULT '',
    start_time TIMESTAMPTZ NOT NULL,
    end_time   TIMESTAMPTZ NOT NULL,
    priority   SMALLINT NOT NULL CHECK (priority BETWEEN 1 AND 3),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_calendar_events_end_after_start CHECK (end_time >= start_time)
);

CREATE INDEX IF NOT EXISTS idx_calendar_events_user_start ON calendar_events (user_id, start_time);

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
