package model

import (
	"strings"
	"time"
)

const (
	EventPriorityMin = 1
	EventPriorityMax = 3
)

// CalendarEvent represents a scheduled calendar event belonging to a specific user.
type CalendarEvent struct {
	ID        int64     `json:"id"`
	UserID    int64     `json:"user_id"`
	Title     string    `json:"title"`
	Category  string    `json:"category"`
	StartTime time.Time `json:"start_time"`
	EndTime   time.Time `json:"end_time"`
	Priority  int       `json:"priority"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}

// Validate checks all calendar event invariants.
func (e *CalendarEvent) Validate() error {
	e.Title = strings.TrimSpace(e.Title)
	e.Category = strings.TrimSpace(e.Category)
	if err := ValidateNonEmpty("title", e.Title); err != nil {
		return err
	}
	if e.StartTime.IsZero() {
		return &ValidationError{Field: "start_time", Message: "is required"}
	}
	if e.EndTime.IsZero() {
		return &ValidationError{Field: "end_time", Message: "is required"}
	}
	if e.EndTime.Before(e.StartTime) {
		return &ValidationError{Field: "end_time", Message: "must not be before start_time"}
	}
	if err := ValidateRange("priority", e.Priority, EventPriorityMin, EventPriorityMax); err != nil {
		return err
	}
	return nil
}

// CreateEventInput holds fields required to create a calendar event.
type CreateEventInput struct {
	Title     string    `json:"title"`
	Category  string    `json:"category"`
	StartTime time.Time `json:"start_time"`
	EndTime   time.Time `json:"end_time"`
	Priority  int       `json:"priority"`
}

// ToEvent builds and validates a CalendarEvent owned by userID.
func (in CreateEventInput) ToEvent(userID int64) (CalendarEvent, error) {
	ev := CalendarEvent{
		UserID:    userID,
		Title:     in.Title,
		Category:  in.Category,
		StartTime: in.StartTime,
		EndTime:   in.EndTime,
		Priority:  in.Priority,
	}
	if err := ev.Validate(); err != nil {
		return CalendarEvent{}, err
	}
	return ev, nil
}

// UpdateEventInput allows editing any subset of a CalendarEvent's attributes.
type UpdateEventInput struct {
	Title     *string    `json:"title,omitempty"`
	Category  *string    `json:"category,omitempty"`
	StartTime *time.Time `json:"start_time,omitempty"`
	EndTime   *time.Time `json:"end_time,omitempty"`
	Priority  *int       `json:"priority,omitempty"`
}

// Apply merges non-nil patch fields onto an existing CalendarEvent and validates the result.
func (u UpdateEventInput) Apply(target *CalendarEvent) error {
	if u.Title != nil {
		target.Title = *u.Title
	}
	if u.Category != nil {
		target.Category = *u.Category
	}
	if u.StartTime != nil {
		target.StartTime = *u.StartTime
	}
	if u.EndTime != nil {
		target.EndTime = *u.EndTime
	}
	if u.Priority != nil {
		target.Priority = *u.Priority
	}
	return target.Validate()
}
