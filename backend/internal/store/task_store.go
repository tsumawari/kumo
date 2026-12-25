package store

import (
	"context"
	"time"

	"github.com/jackc/pgx/v5"

	"github.com/tsumawari/kumo/backend/internal/model"
)

const taskColumns = `id, user_id, title, description, category, deadline, enjoyment, priority, work_time_hours, finished, created_at, updated_at`

func scanTask(row pgx.Row) (model.Task, error) {
	var t model.Task
	err := row.Scan(
		&t.ID, &t.UserID, &t.Title, &t.Description, &t.Category, &t.Deadline,
		&t.Enjoyment, &t.Priority, &t.WorkTimeHours, &t.Finished,
		&t.CreatedAt, &t.UpdatedAt,
	)
	return t, mapPgError(err)
}

// GetUserTasks returns all tasks belonging to userID ordered by deadline.
func (s *PostgresStore) GetUserTasks(ctx context.Context, userID int64) ([]model.Task, error) {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return nil, err
	}
	const q = `SELECT ` + taskColumns + ` FROM tasks WHERE user_id = $1 ORDER BY deadline ASC, id ASC`
	return s.queryTasks(ctx, q, userID)
}

// GetUserTasksInRange returns tasks belonging to userID whose deadline or
// created_at falls within [from, to], ordered by deadline.
func (s *PostgresStore) GetUserTasksInRange(ctx context.Context, userID int64, from, to time.Time) ([]model.Task, error) {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return nil, err
	}
	const q = `
		SELECT ` + taskColumns + `
		FROM tasks
		WHERE user_id = $1
		  AND ((deadline >= $2 AND deadline <= $3) OR (created_at >= $2 AND created_at <= $3))
		ORDER BY deadline ASC, id ASC`
	return s.queryTasks(ctx, q, userID, from, to)
}

func (s *PostgresStore) queryTasks(ctx context.Context, q string, args ...any) ([]model.Task, error) {
	rows, err := s.pool.Query(ctx, q, args...)
	if err != nil {
		return nil, mapPgError(err)
	}
	defer rows.Close()

	tasks := make([]model.Task, 0)
	for rows.Next() {
		t, err := scanTask(rows)
		if err != nil {
			return nil, err
		}
		tasks = append(tasks, t)
	}
	return tasks, mapPgError(rows.Err())
}

// GetTask fetches one task owned by userID.
func (s *PostgresStore) GetTask(ctx context.Context, userID, taskID int64) (model.Task, error) {
	const q = `SELECT ` + taskColumns + ` FROM tasks WHERE id = $1 AND user_id = $2`
	return scanTask(s.pool.QueryRow(ctx, q, taskID, userID))
}

// AddTask inserts a new unfinished task (finished=false) for userID.
func (s *PostgresStore) AddTask(ctx context.Context, userID int64, in model.CreateTaskInput) (model.Task, error) {
	task, err := in.ToTask(userID)
	if err != nil {
		return model.Task{}, err
	}
	const q = `
		INSERT INTO tasks (user_id, title, description, category, deadline, enjoyment, priority, work_time_hours, finished)
		VALUES ($1, $2, $3, $4, $5, $6, $7, $8, FALSE)
		RETURNING ` + taskColumns
	return scanTask(s.pool.QueryRow(
		ctx, q,
		task.UserID, task.Title, task.Description, task.Category, task.Deadline,
		task.Enjoyment, task.Priority, task.WorkTimeHours,
	))
}

// DeleteTask removes a single task belonging to userID.
func (s *PostgresStore) DeleteTask(ctx context.Context, userID, taskID int64) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM tasks WHERE id = $1 AND user_id = $2`, taskID, userID)
	if err != nil {
		return mapPgError(err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

// UpdateTask applies any combination of attribute edits to a user's task atomically.
func (s *PostgresStore) UpdateTask(ctx context.Context, userID, taskID int64, patch model.UpdateTaskInput) (model.Task, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return model.Task{}, mapPgError(err)
	}
	defer func() { _ = tx.Rollback(ctx) }()

	const selectQ = `SELECT ` + taskColumns + ` FROM tasks WHERE id = $1 AND user_id = $2 FOR UPDATE`
	task, err := scanTask(tx.QueryRow(ctx, selectQ, taskID, userID))
	if err != nil {
		return model.Task{}, err
	}

	if err := patch.Apply(&task); err != nil {
		return model.Task{}, err
	}

	const updateQ = `
		UPDATE tasks
		SET title = $3,
		    description = $4,
		    category = $5,
		    deadline = $6,
		    enjoyment = $7,
		    priority = $8,
		    work_time_hours = $9,
		    finished = $10,
		    updated_at = NOW()
		WHERE id = $1 AND user_id = $2
		RETURNING ` + taskColumns
	updated, err := scanTask(tx.QueryRow(
		ctx, updateQ,
		taskID, userID, task.Title, task.Description, task.Category, task.Deadline,
		task.Enjoyment, task.Priority, task.WorkTimeHours, task.Finished,
	))
	if err != nil {
		return model.Task{}, err
	}
	if err := tx.Commit(ctx); err != nil {
		return model.Task{}, mapPgError(err)
	}
	return updated, nil
}

// Convenience single-attribute editors (all DRY wrappers over UpdateTask).

func (s *PostgresStore) UpdateTaskTitle(ctx context.Context, userID, taskID int64, title string) (model.Task, error) {
	return s.UpdateTask(ctx, userID, taskID, model.UpdateTaskInput{Title: &title})
}

func (s *PostgresStore) UpdateTaskDescription(ctx context.Context, userID, taskID int64, description string) (model.Task, error) {
	return s.UpdateTask(ctx, userID, taskID, model.UpdateTaskInput{Description: &description})
}

func (s *PostgresStore) UpdateTaskCategory(ctx context.Context, userID, taskID int64, category string) (model.Task, error) {
	return s.UpdateTask(ctx, userID, taskID, model.UpdateTaskInput{Category: &category})
}

func (s *PostgresStore) UpdateTaskDeadline(ctx context.Context, userID, taskID int64, deadline time.Time) (model.Task, error) {
	return s.UpdateTask(ctx, userID, taskID, model.UpdateTaskInput{Deadline: &deadline})
}

func (s *PostgresStore) UpdateTaskEnjoyment(ctx context.Context, userID, taskID int64, enjoyment int) (model.Task, error) {
	return s.UpdateTask(ctx, userID, taskID, model.UpdateTaskInput{Enjoyment: &enjoyment})
}

func (s *PostgresStore) UpdateTaskPriority(ctx context.Context, userID, taskID int64, priority int) (model.Task, error) {
	return s.UpdateTask(ctx, userID, taskID, model.UpdateTaskInput{Priority: &priority})
}

func (s *PostgresStore) UpdateTaskWorkTime(ctx context.Context, userID, taskID int64, workTimeHours float64) (model.Task, error) {
	return s.UpdateTask(ctx, userID, taskID, model.UpdateTaskInput{WorkTimeHours: &workTimeHours})
}

func (s *PostgresStore) UpdateTaskFinished(ctx context.Context, userID, taskID int64, finished bool) (model.Task, error) {
	return s.UpdateTask(ctx, userID, taskID, model.UpdateTaskInput{Finished: &finished})
}
