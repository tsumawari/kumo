package model

import (
	"math"
	"time"
)

// UserWeights stores per-user gate routing and list-priority tuning weights.
type UserWeights struct {
	UserID              int64     `json:"user_id"`
	ImportanceWeight    float64   `json:"importance_weight"`
	TimeOfWorkWeight    float64   `json:"time_of_work_weight"`
	DeadlineWeight      float64   `json:"deadline_weight"`
	ThreshWork          float64   `json:"thresh_work"`
	ImportanceExponent  float64   `json:"importance_exponent"`
	PressureComponent   float64   `json:"pressure_component"`
	DeadlineBuffer      float64   `json:"deadline_buffer"`
	EnjoymentWeight     float64   `json:"enjoyment_weight"`
	SlackDeadlineWeight float64   `json:"slack_deadline_weight"`
	DeadlineCap         float64   `json:"deadline_cap"`
	UpdatedAt           time.Time `json:"updated_at,omitempty"`
}

// Validate checks that all weights are finite and positive divisors hold.
func (w UserWeights) Validate() error {
	checks := []struct {
		field string
		val   float64
		pos   bool
	}{
		{"importance_weight", w.ImportanceWeight, false},
		{"time_of_work_weight", w.TimeOfWorkWeight, false},
		{"deadline_weight", w.DeadlineWeight, false},
		{"thresh_work", w.ThreshWork, false},
		{"importance_exponent", w.ImportanceExponent, false},
		{"pressure_component", w.PressureComponent, false},
		{"deadline_buffer", w.DeadlineBuffer, true},
		{"enjoyment_weight", w.EnjoymentWeight, false},
		{"slack_deadline_weight", w.SlackDeadlineWeight, false},
		{"deadline_cap", w.DeadlineCap, true},
	}
	for _, c := range checks {
		if math.IsNaN(c.val) || math.IsInf(c.val, 0) {
			return &ValidationError{Field: c.field, Message: "must be a finite number"}
		}
		if c.pos && c.val <= 0 {
			return &ValidationError{Field: c.field, Message: "must be > 0"}
		}
	}
	return nil
}
