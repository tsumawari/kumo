package model

import (
	"math"
	"strings"
	"time"
)

const (
	TaskEnjoymentMin = 1
	TaskEnjoymentMax = 10
	TaskPriorityMin  = 1
	TaskPriorityMax  = 10
)

// Task represents a user-owned task.
// Finished always initializes to false (0) on creation.
type Task struct {
	ID            int64     `json:"id"`
	UserID        int64     `json:"user_id"`
	Title         string    `json:"title"`
	Description   string    `json:"description"`
	Category      string    `json:"category"`
	Deadline        time.Time `json:"deadline"`
	Enjoyment     int       `json:"enjoyment"`
	Priority      int       `json:"priority"`
	WorkTimeHours float64   `json:"work_time_hours"`
	Finished      bool      `json:"finished"`
	CreatedAt       time.Time `json:"created_at"`
	UpdatedAt       time.Time `json:"updated_at"`
}

// Validate ensures all task invariants hold.
func (t *Task) Validate() error {
	t.Title = strings.TrimSpace(t.Title)
	t.Description = strings.TrimSpace(t.Description)
	t.Category = strings.TrimSpace(t.Category)
	if err := ValidateNonEmpty("title", t.Title); err != nil {
		return err
	}
	if t.Deadline.IsZero() {
		return &ValidationError{Field: "deadline", Message: "is required"}
	}
	if err := ValidateRange("enjoyment", t.Enjoyment, TaskEnjoymentMin, TaskEnjoymentMax); err != nil {
		return err
	}
	if err := ValidateRange("priority", t.Priority, TaskPriorityMin, TaskPriorityMax); err != nil {
		return err
	}
	if math.IsNaN(t.WorkTimeHours) || math.IsInf(t.WorkTimeHours, 0) || t.WorkTimeHours <= 0 {
		return &ValidationError{Field: "work_time_hours", Message: "must be > 0"}
	}
	return nil
}

// CreateTaskInput holds fields for creating a task (finished always starts false).
type CreateTaskInput struct {
	Title         string    `json:"title"`
	Description   string    `json:"description"`
	Category      string    `json:"category"`
	Deadline      time.Time `json:"deadline"`
	Enjoyment     int       `json:"enjoyment"`
	Priority      int       `json:"priority"`
	WorkTimeHours float64   `json:"work_time_hours"`
}

// ToTask builds and validates a new unfinished Task for the given user.
func (in CreateTaskInput) ToTask(userID int64) (Task, error) {
	task := Task{
		UserID:        userID,
		Title:         in.Title,
		Description:   in.Description,
		Category:      in.Category,
		Deadline:      in.Deadline,
		Enjoyment:     in.Enjoyment,
		Priority:      in.Priority,
		WorkTimeHours: in.WorkTimeHours,
		Finished:      false,
	}
	if err := task.Validate(); err != nil {
		return Task{}, err
	}
	return task, nil
}

// UpdateTaskInput allows editing any subset of a Task's attributes.
type UpdateTaskInput struct {
	Title         *string    `json:"title,omitempty"`
	Description   *string    `json:"description,omitempty"`
	Category      *string    `json:"category,omitempty"`
	Deadline      *time.Time `json:"deadline,omitempty"`
	Enjoyment     *int       `json:"enjoyment,omitempty"`
	Priority      *int       `json:"priority,omitempty"`
	WorkTimeHours *float64   `json:"work_time_hours,omitempty"`
	Finished      *bool      `json:"finished,omitempty"`
}

// Apply merges non-nil patch fields onto an existing Task and validates the result.
func (u UpdateTaskInput) Apply(target *Task) error {
	if u.Title != nil {
		target.Title = *u.Title
	}
	if u.Description != nil {
		target.Description = *u.Description
	}
	if u.Category != nil {
		target.Category = *u.Category
	}
	if u.Deadline != nil {
		target.Deadline = *u.Deadline
	}
	if u.Enjoyment != nil {
		target.Enjoyment = *u.Enjoyment
	}
	if u.Priority != nil {
		target.Priority = *u.Priority
	}
	if u.WorkTimeHours != nil {
		target.WorkTimeHours = *u.WorkTimeHours
	}
	if u.Finished != nil {
		target.Finished = *u.Finished
	}
	return target.Validate()
}
