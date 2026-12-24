package model

import (
	"fmt"
	"strings"
)

// ValidationError represents invalid domain input and maps to HTTP 400.
type ValidationError struct {
	Field   string
	Message string
}

func (e *ValidationError) Error() string {
	return fmt.Sprintf("invalid %s: %s", e.Field, e.Message)
}

// ValidateRange ensures an integer value lies within [min, max].
func ValidateRange(field string, value, min, max int) error {
	if value < min || value > max {
		return &ValidationError{
			Field:   field,
			Message: fmt.Sprintf("must be between %d and %d (got %d)", min, max, value),
		}
	}
	return nil
}

// ValidateNonEmpty ensures a required string field is not blank.
func ValidateNonEmpty(field, value string) error {
	if strings.TrimSpace(value) == "" {
		return &ValidationError{
			Field:   field,
			Message: "must not be empty",
		}
	}
	return nil
}
