package store

import (
	"context"
	"errors"

	"github.com/jackc/pgx/v5"

	"github.com/tsumawari/kumo/backend/internal/model"
)

const settingsColumns = `user_id, description, system_prompt_extra, context_past_days, context_future_days, auto_sync_on_open, last_auto_sync_date, temperature, max_tokens, importance_weight, time_of_work_weight, deadline_weight, thresh_work, importance_exponent, pressure_component, deadline_buffer, enjoyment_weight, slack_deadline_weight, deadline_cap, updated_at`

func scanSettings(row pgx.Row) (model.UserSettings, error) {
	var s model.UserSettings
	err := row.Scan(
		&s.UserID,
		&s.Description,
		&s.SystemPromptExtra,
		&s.ContextPastDays,
		&s.ContextFutureDays,
		&s.AutoSyncOnOpen,
		&s.LastAutoSyncDate,
		&s.Temperature,
		&s.MaxTokens,
		&s.ImportanceWeight,
		&s.TimeOfWorkWeight,
		&s.DeadlineWeight,
		&s.ThreshWork,
		&s.ImportanceExponent,
		&s.PressureComponent,
		&s.DeadlineBuffer,
		&s.EnjoymentWeight,
		&s.SlackDeadlineWeight,
		&s.DeadlineCap,
		&s.UpdatedAt,
	)
	return s, mapPgError(err)
}

// GetUserSettings returns saved cross-device settings for userID, or ErrNotFound if defaults apply.
func (s *PostgresStore) GetUserSettings(ctx context.Context, userID int64) (model.UserSettings, error) {
	const q = `SELECT ` + settingsColumns + ` FROM user_settings WHERE user_id = $1`
	return scanSettings(s.pool.QueryRow(ctx, q, userID))
}

// UpsertUserSettings validates and saves the full UserSettings row for userID.
func (s *PostgresStore) UpsertUserSettings(ctx context.Context, userID int64, in model.UserSettings) (model.UserSettings, error) {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return model.UserSettings{}, err
	}
	if err := in.Validate(); err != nil {
		return model.UserSettings{}, err
	}
	const q = `
		INSERT INTO user_settings (
			user_id, description, system_prompt_extra, context_past_days, context_future_days,
			auto_sync_on_open, last_auto_sync_date, temperature, max_tokens,
			importance_weight, time_of_work_weight, deadline_weight, thresh_work,
			importance_exponent, pressure_component, deadline_buffer,
			enjoyment_weight, slack_deadline_weight, deadline_cap, updated_at
		) VALUES (
			$1, $2, $3, $4, $5,
			$6, $7, $8, $9,
			$10, $11, $12, $13,
			$14, $15, $16,
			$17, $18, $19, NOW()
		)
		ON CONFLICT (user_id) DO UPDATE SET
			description           = EXCLUDED.description,
			system_prompt_extra   = EXCLUDED.system_prompt_extra,
			context_past_days     = EXCLUDED.context_past_days,
			context_future_days   = EXCLUDED.context_future_days,
			auto_sync_on_open     = EXCLUDED.auto_sync_on_open,
			last_auto_sync_date   = EXCLUDED.last_auto_sync_date,
			temperature           = EXCLUDED.temperature,
			max_tokens            = EXCLUDED.max_tokens,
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
		RETURNING ` + settingsColumns
	return scanSettings(s.pool.QueryRow(
		ctx, q,
		userID,
		in.Description, in.SystemPromptExtra, in.ContextPastDays, in.ContextFutureDays,
		in.AutoSyncOnOpen, in.LastAutoSyncDate, in.Temperature, in.MaxTokens,
		in.ImportanceWeight, in.TimeOfWorkWeight, in.DeadlineWeight, in.ThreshWork,
		in.ImportanceExponent, in.PressureComponent, in.DeadlineBuffer,
		in.EnjoymentWeight, in.SlackDeadlineWeight, in.DeadlineCap,
	))
}

// PatchUserSettings merges partial updates into the user's current settings (starting from defaults if none exist).
func (s *PostgresStore) PatchUserSettings(ctx context.Context, userID int64, defaults model.UserSettings, patch model.UpdateSettingsInput) (model.UserSettings, error) {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return model.UserSettings{}, err
	}
	cur, err := s.GetUserSettings(ctx, userID)
	if errors.Is(err, ErrNotFound) {
		cur = defaults
		cur.UserID = userID
	} else if err != nil {
		return model.UserSettings{}, err
	}
	merged := cur.ApplyPatch(patch)
	return s.UpsertUserSettings(ctx, userID, merged)
}

// ResetUserSettings removes the user_settings row so package defaults apply.
func (s *PostgresStore) ResetUserSettings(ctx context.Context, userID int64) error {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return err
	}
	_, err := s.pool.Exec(ctx, `DELETE FROM user_settings WHERE user_id = $1`, userID)
	return mapPgError(err)
}
