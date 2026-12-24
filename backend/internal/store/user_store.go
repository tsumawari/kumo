package store

import (
	"context"

	"github.com/jackc/pgx/v5"

	"github.com/tsumawari/kumo/backend/internal/model"
)

func scanUser(row pgx.Row) (model.User, error) {
	var u model.User
	err := row.Scan(&u.ID, &u.Name, &u.Email, &u.CreatedAt, &u.UpdatedAt)
	return u, mapPgError(err)
}

// CreateUser inserts a new user after validating input.
func (s *PostgresStore) CreateUser(ctx context.Context, in model.CreateUserInput) (model.User, error) {
	if err := in.Validate(); err != nil {
		return model.User{}, err
	}
	const q = `
		INSERT INTO users (name, email)
		VALUES ($1, $2)
		RETURNING id, name, email, created_at, updated_at`
	return scanUser(s.pool.QueryRow(ctx, q, in.Name, in.Email))
}

// GetUser fetches one user by ID.
func (s *PostgresStore) GetUser(ctx context.Context, userID int64) (model.User, error) {
	const q = `SELECT id, name, email, created_at, updated_at FROM users WHERE id = $1`
	return scanUser(s.pool.QueryRow(ctx, q, userID))
}

// ListUsers returns all users ordered by ID.
func (s *PostgresStore) ListUsers(ctx context.Context) ([]model.User, error) {
	const q = `SELECT id, name, email, created_at, updated_at FROM users ORDER BY id ASC`
	rows, err := s.pool.Query(ctx, q)
	if err != nil {
		return nil, mapPgError(err)
	}
	defer rows.Close()

	users := make([]model.User, 0)
	for rows.Next() {
		u, err := scanUser(rows)
		if err != nil {
			return nil, err
		}
		users = append(users, u)
	}
	return users, mapPgError(rows.Err())
}

// DeleteUser deletes a user and cascades to their tasks and calendar events.
func (s *PostgresStore) DeleteUser(ctx context.Context, userID int64) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM users WHERE id = $1`, userID)
	if err != nil {
		return mapPgError(err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}
