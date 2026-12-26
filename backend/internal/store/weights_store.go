package store

import (
	"context"

	"github.com/jackc/pgx/v5"

	"github.com/tsumawari/kumo/backend/internal/model"
)

const weightColumns = `user_id, importance_weight, time_of_work_weight, deadline_weight, thresh_work, importance_exponent, pressure_component, deadline_buffer, enjoyment_weight, slack_deadline_weight, deadline_cap, updated_at`

func scanWeights(row pgx.Row) (model.UserWeights, error) {
	var w model.UserWeights
	err := row.Scan(
		&w.UserID,
		&w.ImportanceWeight,
		&w.TimeOfWorkWeight,
		&w.DeadlineWeight,
		&w.ThreshWork,
		&w.ImportanceExponent,
		&w.PressureComponent,
		&w.DeadlineBuffer,
		&w.EnjoymentWeight,
		&w.SlackDeadlineWeight,
		&w.DeadlineCap,
		&w.UpdatedAt,
	)
	return w, mapPgError(err)
}

// GetUserWeights reads the 10 routing & priority weights from the unified `user_settings` table.
func (s *PostgresStore) GetUserWeights(ctx context.Context, userID int64) (model.UserWeights, error) {
	const q = `SELECT ` + weightColumns + ` FROM user_settings WHERE user_id = $1`
	return scanWeights(s.pool.QueryRow(ctx, q, userID))
}

// UpsertUserWeights updates ONLY the 10 weight columns in `user_settings`, preserving prompts and other preferences.
func (s *PostgresStore) UpsertUserWeights(ctx context.Context, userID int64, in model.UserWeights) (model.UserWeights, error) {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return model.UserWeights{}, err
	}
	if err := in.Validate(); err != nil {
		return model.UserWeights{}, err
	}
	const q = `
		INSERT INTO user_settings (
			user_id, importance_weight, time_of_work_weight, deadline_weight, thresh_work,
			importance_exponent, pressure_component, deadline_buffer,
			enjoyment_weight, slack_deadline_weight, deadline_cap, updated_at
		) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW())
		ON CONFLICT (user_id) DO UPDATE SET
			importance_weight     = EXCLUDED.importance_weight,
			time_of_work_weight   = EXCLUDED.time_of_work_weight,
			deadline_weight       = EXCLUDED.deadline_weight,
			thresh_work           = EXCLUDED.thresh_work,
			importance_exponent   = EXCLUDED.importance_exponent,
			pressure_component    = EXCLUDED.pressure_component,
			deadline_buffer       = EXCLUDED.deadline_buffer,
			enjoyment_weight      = EXCLUDED.enjoyment_weight,
			slack_deadline_weight = EXCLUDED.slack_deadline_weight,
			deadline_cap          = EXCLUDED.deadline_cap,
			updated_at            = NOW()
		RETURNING ` + weightColumns
	return scanWeights(s.pool.QueryRow(
		ctx, q,
		userID,
		in.ImportanceWeight, in.TimeOfWorkWeight, in.DeadlineWeight, in.ThreshWork,
		in.ImportanceExponent, in.PressureComponent, in.DeadlineBuffer,
		in.EnjoymentWeight, in.SlackDeadlineWeight, in.DeadlineCap,
	))
}

// ResetUserWeights resets ONLY the 10 weight columns in `user_settings` back to schema defaults,
// keeping the user's saved prompts and profile intact.
func (s *PostgresStore) ResetUserWeights(ctx context.Context, userID int64) error {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return err
	}
	const q = `
		UPDATE user_settings SET
			importance_weight     = DEFAULT,
			time_of_work_weight   = DEFAULT,
			deadline_weight       = DEFAULT,
			thresh_work           = DEFAULT,
			importance_exponent   = DEFAULT,
			pressure_component    = DEFAULT,
			deadline_buffer       = DEFAULT,
			enjoyment_weight      = DEFAULT,
			slack_deadline_weight = DEFAULT,
			deadline_cap          = DEFAULT,
			updated_at            = NOW()
		WHERE user_id = $1`
	_, err := s.pool.Exec(ctx, q, userID)
	return mapPgError(err)
}
