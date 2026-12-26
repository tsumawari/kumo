package model

import (
	"math"
	"time"
)

// Default synced assistant settings matching desktop and mobile defaults.
const (
	DefaultContextPastDays   = 3
	DefaultContextFutureDays = 14
	DefaultAutoSyncOnOpen    = true
	DefaultTemperature       = 0.4
	DefaultMaxTokens         = 1024
)

// UserSettings stores all cross-device per-user Kumo settings:
// persona/system prompts, rolling context window, daily auto-sync coordination,
// shared LLM generation parameters, and all 10 gate/priority routing weights.
type UserSettings struct {
	UserID            int64  `json:"user_id"`
	Description       string `json:"description"`
	SystemPromptExtra string `json:"system_prompt_extra"`
	ContextPastDays   int    `json:"context_past_days"`
	ContextFutureDays int    `json:"context_future_days"`
	AutoSyncOnOpen    bool   `json:"auto_sync_on_open"`
	LastAutoSyncDate  string `json:"last_auto_sync_date"`
	Temperature       float64 `json:"temperature"`
	MaxTokens         int     `json:"max_tokens"`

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

// UpdateSettingsInput allows partial updates (PATCH) to any subset of UserSettings.
type UpdateSettingsInput struct {
	Description         *string  `json:"description,omitempty"`
	SystemPromptExtra   *string  `json:"system_prompt_extra,omitempty"`
	ContextPastDays     *int     `json:"context_past_days,omitempty"`
	ContextFutureDays   *int     `json:"context_future_days,omitempty"`
	AutoSyncOnOpen      *bool    `json:"auto_sync_on_open,omitempty"`
	LastAutoSyncDate    *string  `json:"last_auto_sync_date,omitempty"`
	Temperature         *float64 `json:"temperature,omitempty"`
	MaxTokens           *int     `json:"max_tokens,omitempty"`
	ImportanceWeight    *float64 `json:"importance_weight,omitempty"`
	TimeOfWorkWeight    *float64 `json:"time_of_work_weight,omitempty"`
	DeadlineWeight      *float64 `json:"deadline_weight,omitempty"`
	ThreshWork          *float64 `json:"thresh_work,omitempty"`
	ImportanceExponent  *float64 `json:"importance_exponent,omitempty"`
	PressureComponent   *float64 `json:"pressure_component,omitempty"`
	DeadlineBuffer      *float64 `json:"deadline_buffer,omitempty"`
	EnjoymentWeight     *float64 `json:"enjoyment_weight,omitempty"`
	SlackDeadlineWeight *float64 `json:"slack_deadline_weight,omitempty"`
	DeadlineCap         *float64 `json:"deadline_cap,omitempty"`
}

// DefaultUserSettings builds a UserSettings populated with package defaults.
func DefaultUserSettings(userID int64, defaultWeights UserWeights) UserSettings {
	return UserSettings{
		UserID:              userID,
		Description:         "",
		SystemPromptExtra:   "",
		ContextPastDays:     DefaultContextPastDays,
		ContextFutureDays:   DefaultContextFutureDays,
		AutoSyncOnOpen:      DefaultAutoSyncOnOpen,
		LastAutoSyncDate:    "",
		Temperature:         DefaultTemperature,
		MaxTokens:           DefaultMaxTokens,
		ImportanceWeight:    defaultWeights.ImportanceWeight,
		TimeOfWorkWeight:    defaultWeights.TimeOfWorkWeight,
		DeadlineWeight:      defaultWeights.DeadlineWeight,
		ThreshWork:          defaultWeights.ThreshWork,
		ImportanceExponent:  defaultWeights.ImportanceExponent,
		PressureComponent:   defaultWeights.PressureComponent,
		DeadlineBuffer:      defaultWeights.DeadlineBuffer,
		EnjoymentWeight:     defaultWeights.EnjoymentWeight,
		SlackDeadlineWeight: defaultWeights.SlackDeadlineWeight,
		DeadlineCap:         defaultWeights.DeadlineCap,
	}
}

// Weights projects the 10 routing & priority weights out of UserSettings.
func (s UserSettings) Weights() UserWeights {
	return UserWeights{
		UserID:              s.UserID,
		ImportanceWeight:    s.ImportanceWeight,
		TimeOfWorkWeight:    s.TimeOfWorkWeight,
		DeadlineWeight:      s.DeadlineWeight,
		ThreshWork:          s.ThreshWork,
		ImportanceExponent:  s.ImportanceExponent,
		PressureComponent:   s.PressureComponent,
		DeadlineBuffer:      s.DeadlineBuffer,
		EnjoymentWeight:     s.EnjoymentWeight,
		SlackDeadlineWeight: s.SlackDeadlineWeight,
		DeadlineCap:         s.DeadlineCap,
		UpdatedAt:           s.UpdatedAt,
	}
}

// ApplyPatch merges non-nil fields from patch into a copy of s.
func (s UserSettings) ApplyPatch(p UpdateSettingsInput) UserSettings {
	if p.Description != nil {
		s.Description = *p.Description
	}
	if p.SystemPromptExtra != nil {
		s.SystemPromptExtra = *p.SystemPromptExtra
	}
	if p.ContextPastDays != nil {
		s.ContextPastDays = *p.ContextPastDays
	}
	if p.ContextFutureDays != nil {
		s.ContextFutureDays = *p.ContextFutureDays
	}
	if p.AutoSyncOnOpen != nil {
		s.AutoSyncOnOpen = *p.AutoSyncOnOpen
	}
	if p.LastAutoSyncDate != nil {
		s.LastAutoSyncDate = *p.LastAutoSyncDate
	}
	if p.Temperature != nil {
		s.Temperature = *p.Temperature
	}
	if p.MaxTokens != nil {
		s.MaxTokens = *p.MaxTokens
	}
	if p.ImportanceWeight != nil {
		s.ImportanceWeight = *p.ImportanceWeight
	}
	if p.TimeOfWorkWeight != nil {
		s.TimeOfWorkWeight = *p.TimeOfWorkWeight
	}
	if p.DeadlineWeight != nil {
		s.DeadlineWeight = *p.DeadlineWeight
	}
	if p.ThreshWork != nil {
		s.ThreshWork = *p.ThreshWork
	}
	if p.ImportanceExponent != nil {
		s.ImportanceExponent = *p.ImportanceExponent
	}
	if p.PressureComponent != nil {
		s.PressureComponent = *p.PressureComponent
	}
	if p.DeadlineBuffer != nil {
		s.DeadlineBuffer = *p.DeadlineBuffer
	}
	if p.EnjoymentWeight != nil {
		s.EnjoymentWeight = *p.EnjoymentWeight
	}
	if p.SlackDeadlineWeight != nil {
		s.SlackDeadlineWeight = *p.SlackDeadlineWeight
	}
	if p.DeadlineCap != nil {
		s.DeadlineCap = *p.DeadlineCap
	}
	return s
}

// Validate checks bounds for context window, LLM params, and all 10 routing weights.
func (s UserSettings) Validate() error {
	if err := ValidateRange("context_past_days", s.ContextPastDays, 1, 30); err != nil {
		return err
	}
	if err := ValidateRange("context_future_days", s.ContextFutureDays, 1, 90); err != nil {
		return err
	}
	if math.IsNaN(s.Temperature) || math.IsInf(s.Temperature, 0) || s.Temperature < 0.0 || s.Temperature > 2.0 {
		return &ValidationError{Field: "temperature", Message: "must be between 0.0 and 2.0"}
	}
	if err := ValidateRange("max_tokens", s.MaxTokens, 128, 8192); err != nil {
		return err
	}
	return s.Weights().Validate()
}
