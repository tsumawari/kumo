package model

import (
	"strings"
	"time"
)

// User represents a Kumo user who owns tasks and calendar events.
type User struct {
	ID        int64     `json:"id"`
	Name      string    `json:"name"`
	Email     string    `json:"email"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}

// CreateUserInput carries fields required to create a new user.
type CreateUserInput struct {
	Name  string `json:"name"`
	Email string `json:"email"`
}

// Validate checks user input fields.
func (in *CreateUserInput) Validate() error {
	in.Name = strings.TrimSpace(in.Name)
	in.Email = strings.TrimSpace(strings.ToLower(in.Email))
	if err := ValidateNonEmpty("name", in.Name); err != nil {
		return err
	}
	if err := ValidateNonEmpty("email", in.Email); err != nil {
		return err
	}
	return nil
}
