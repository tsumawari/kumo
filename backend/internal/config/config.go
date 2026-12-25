package config

import "os"

// Config holds runtime settings loaded from environment variables.
type Config struct {
	Port        string
	DatabaseURL string
}

// Load reads backend configuration from the environment with local defaults.
func Load() Config {
	return Config{
		Port:        envOrDefault("PORT", "47821"),
		DatabaseURL: envOrDefault("DATABASE_URL", "postgres://kumo:kumo@localhost:5432/kumo?sslmode=disable"),
	}
}

func envOrDefault(key, fallback string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return fallback
}
