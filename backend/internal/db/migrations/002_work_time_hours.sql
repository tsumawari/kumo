-- Migrate existing databases from work_time_seconds (BIGINT) to work_time_hours (DOUBLE PRECISION).
-- Safe to run repeatedly and a no-op on fresh databases created with 001_init.sql.

DO $$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM information_schema.columns
        WHERE table_schema = 'public'
          AND table_name = 'tasks'
          AND column_name = 'work_time_seconds'
    ) THEN
        ALTER TABLE tasks
            ADD COLUMN IF NOT EXISTS work_time_hours DOUBLE PRECISION;

        UPDATE tasks
            SET work_time_hours = GREATEST(work_time_seconds::DOUBLE PRECISION / 3600.0, 0.01)
            WHERE work_time_hours IS NULL;

        ALTER TABLE tasks
            ALTER COLUMN work_time_hours SET NOT NULL;

        ALTER TABLE tasks
            DROP CONSTRAINT IF EXISTS tasks_work_time_hours_check;

        ALTER TABLE tasks
            ADD CONSTRAINT tasks_work_time_hours_check CHECK (work_time_hours > 0);

        ALTER TABLE tasks
            DROP COLUMN work_time_seconds;
    END IF;
END $$;
