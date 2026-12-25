package store

import (
	"context"
	"time"

	"github.com/jackc/pgx/v5"

	"github.com/tsumawari/kumo/backend/internal/model"
)

const eventColumns = `id, user_id, title, category, start_time, end_time, priority, created_at, updated_at`

func scanEvent(row pgx.Row) (model.CalendarEvent, error) {
	var e model.CalendarEvent
	err := row.Scan(
		&e.ID, &e.UserID, &e.Title, &e.Category,
		&e.StartTime, &e.EndTime, &e.Priority,
		&e.CreatedAt, &e.UpdatedAt,
	)
	return e, mapPgError(err)
}

// GetUserEvents returns all calendar events belonging to userID ordered by start_time.
func (s *PostgresStore) GetUserEvents(ctx context.Context, userID int64) ([]model.CalendarEvent, error) {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return nil, err
	}
	const q = `SELECT ` + eventColumns + ` FROM calendar_events WHERE user_id = $1 ORDER BY start_time ASC, id ASC`
	return s.queryEvents(ctx, q, userID)
}

// GetUserEventsInRange returns calendar events belonging to userID that overlap
// [from, to], ordered by start_time.
func (s *PostgresStore) GetUserEventsInRange(ctx context.Context, userID int64, from, to time.Time) ([]model.CalendarEvent, error) {
	if _, err := s.GetUser(ctx, userID); err != nil {
		return nil, err
	}
	const q = `
		SELECT ` + eventColumns + `
		FROM calendar_events
		WHERE user_id = $1
		  AND end_time >= $2
		  AND start_time <= $3
		ORDER BY start_time ASC, id ASC`
	return s.queryEvents(ctx, q, userID, from, to)
}

func (s *PostgresStore) queryEvents(ctx context.Context, q string, args ...any) ([]model.CalendarEvent, error) {
	rows, err := s.pool.Query(ctx, q, args...)
	if err != nil {
		return nil, mapPgError(err)
	}
	defer rows.Close()

	events := make([]model.CalendarEvent, 0)
	for rows.Next() {
		e, err := scanEvent(rows)
		if err != nil {
			return nil, err
		}
		events = append(events, e)
	}
	return events, mapPgError(rows.Err())
}

// GetEvent fetches one calendar event owned by userID.
func (s *PostgresStore) GetEvent(ctx context.Context, userID, eventID int64) (model.CalendarEvent, error) {
	const q = `SELECT ` + eventColumns + ` FROM calendar_events WHERE id = $1 AND user_id = $2`
	return scanEvent(s.pool.QueryRow(ctx, q, eventID, userID))
}

// AddEvent creates a new calendar event owned by userID.
func (s *PostgresStore) AddEvent(ctx context.Context, userID int64, in model.CreateEventInput) (model.CalendarEvent, error) {
	ev, err := in.ToEvent(userID)
	if err != nil {
		return model.CalendarEvent{}, err
	}
	const q = `
		INSERT INTO calendar_events (user_id, title, category, start_time, end_time, priority)
		VALUES ($1, $2, $3, $4, $5, $6)
		RETURNING ` + eventColumns
	return scanEvent(s.pool.QueryRow(
		ctx, q,
		ev.UserID, ev.Title, ev.Category, ev.StartTime, ev.EndTime, ev.Priority,
	))
}

// DeleteEvent removes a single calendar event belonging to userID.
func (s *PostgresStore) DeleteEvent(ctx context.Context, userID, eventID int64) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM calendar_events WHERE id = $1 AND user_id = $2`, eventID, userID)
	if err != nil {
		return mapPgError(err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

// UpdateEvent applies any combination of attribute edits to a user's event atomically.
func (s *PostgresStore) UpdateEvent(ctx context.Context, userID, eventID int64, patch model.UpdateEventInput) (model.CalendarEvent, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return model.CalendarEvent{}, mapPgError(err)
	}
	defer func() { _ = tx.Rollback(ctx) }()

	const selectQ = `SELECT ` + eventColumns + ` FROM calendar_events WHERE id = $1 AND user_id = $2 FOR UPDATE`
	ev, err := scanEvent(tx.QueryRow(ctx, selectQ, eventID, userID))
	if err != nil {
		return model.CalendarEvent{}, err
	}

	if err := patch.Apply(&ev); err != nil {
		return model.CalendarEvent{}, err
	}

	const updateQ = `
		UPDATE calendar_events
		SET title = $3,
		    category = $4,
		    start_time = $5,
		    end_time = $6,
		    priority = $7,
		    updated_at = NOW()
		WHERE id = $1 AND user_id = $2
		RETURNING ` + eventColumns
	updated, err := scanEvent(tx.QueryRow(
		ctx, updateQ,
		eventID, userID, ev.Title, ev.Category, ev.StartTime, ev.EndTime, ev.Priority,
	))
	if err != nil {
		return model.CalendarEvent{}, err
	}
	if err := tx.Commit(ctx); err != nil {
		return model.CalendarEvent{}, mapPgError(err)
	}
	return updated, nil
}

// Convenience single-attribute editors (all DRY wrappers over UpdateEvent).

func (s *PostgresStore) UpdateEventTitle(ctx context.Context, userID, eventID int64, title string) (model.CalendarEvent, error) {
	return s.UpdateEvent(ctx, userID, eventID, model.UpdateEventInput{Title: &title})
}

func (s *PostgresStore) UpdateEventCategory(ctx context.Context, userID, eventID int64, category string) (model.CalendarEvent, error) {
	return s.UpdateEvent(ctx, userID, eventID, model.UpdateEventInput{Category: &category})
}

func (s *PostgresStore) UpdateEventStart(ctx context.Context, userID, eventID int64, startTime time.Time) (model.CalendarEvent, error) {
	return s.UpdateEvent(ctx, userID, eventID, model.UpdateEventInput{StartTime: &startTime})
}

func (s *PostgresStore) UpdateEventEnd(ctx context.Context, userID, eventID int64, endTime time.Time) (model.CalendarEvent, error) {
	return s.UpdateEvent(ctx, userID, eventID, model.UpdateEventInput{EndTime: &endTime})
}

func (s *PostgresStore) UpdateEventPriority(ctx context.Context, userID, eventID int64, priority int) (model.CalendarEvent, error) {
	return s.UpdateEvent(ctx, userID, eventID, model.UpdateEventInput{Priority: &priority})
}
