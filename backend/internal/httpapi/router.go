package httpapi

import (
	"context"
	"net/http"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/tasklist"
	"github.com/tsumawari/kumo/backend/internal/ws"
)

// Store defines the persistence operations consumed by the HTTP API handlers.
type Store interface {
	CreateUser(ctx context.Context, in model.CreateUserInput) (model.User, error)
	GetUser(ctx context.Context, userID int64) (model.User, error)
	ListUsers(ctx context.Context) ([]model.User, error)
	DeleteUser(ctx context.Context, userID int64) error

	GetUserTasks(ctx context.Context, userID int64) ([]model.Task, error)
	GetUserTasksInRange(ctx context.Context, userID int64, from, to time.Time) ([]model.Task, error)
	GetTask(ctx context.Context, userID, taskID int64) (model.Task, error)
	AddTask(ctx context.Context, userID int64, in model.CreateTaskInput) (model.Task, error)
	DeleteTask(ctx context.Context, userID, taskID int64) error
	UpdateTask(ctx context.Context, userID, taskID int64, patch model.UpdateTaskInput) (model.Task, error)

	GetUserEvents(ctx context.Context, userID int64) ([]model.CalendarEvent, error)
	GetUserEventsInRange(ctx context.Context, userID int64, from, to time.Time) ([]model.CalendarEvent, error)
	GetEvent(ctx context.Context, userID, eventID int64) (model.CalendarEvent, error)
	AddEvent(ctx context.Context, userID int64, in model.CreateEventInput) (model.CalendarEvent, error)
	DeleteEvent(ctx context.Context, userID, eventID int64) error
	UpdateEvent(ctx context.Context, userID, eventID int64, patch model.UpdateEventInput) (model.CalendarEvent, error)

	GetUserWeights(ctx context.Context, userID int64) (model.UserWeights, error)
	UpsertUserWeights(ctx context.Context, userID int64, in model.UserWeights) (model.UserWeights, error)
	ResetUserWeights(ctx context.Context, userID int64) error

	GetUserSettings(ctx context.Context, userID int64) (model.UserSettings, error)
	UpsertUserSettings(ctx context.Context, userID int64, in model.UserSettings) (model.UserSettings, error)
	PatchUserSettings(ctx context.Context, userID int64, defaults model.UserSettings, patch model.UpdateSettingsInput) (model.UserSettings, error)
	ResetUserSettings(ctx context.Context, userID int64) error
}

// NewRouter registers all Kumo REST and WebSocket endpoints on a standard http.ServeMux.
func NewRouter(s Store) http.Handler {
	return NewRouterWithDeps(s, tasklist.NewManager(s, nil), ws.NewHub())
}

// NewRouterWithTaskLists registers all endpoints using an explicit tasklist.Manager.
func NewRouterWithTaskLists(s Store, lists *tasklist.Manager) http.Handler {
	return NewRouterWithDeps(s, lists, ws.NewHub())
}

// NewRouterWithDeps registers all REST and WebSocket endpoints using explicit dependencies.
func NewRouterWithDeps(s Store, lists *tasklist.Manager, hub *ws.Hub) http.Handler {
	if lists == nil {
		lists = tasklist.NewManager(s, nil)
	}
	if hub == nil {
		hub = ws.NewHub()
	}
	mux := http.NewServeMux()
	h := &api{store: s, lists: lists, hub: hub}

	mux.HandleFunc("GET /health", func(w http.ResponseWriter, _ *http.Request) {
		writeJSON(w, http.StatusOK, map[string]string{"status": "ok"})
	})

	// Users
	mux.HandleFunc("POST /api/users", h.createUser)
	mux.HandleFunc("GET /api/users", h.listUsers)
	mux.HandleFunc("GET /api/users/{userID}", h.getUser)
	mux.HandleFunc("DELETE /api/users/{userID}", h.deleteUser)

	// User tasks
	mux.HandleFunc("GET /api/users/{userID}/tasks", h.getUserTasks)
	mux.HandleFunc("POST /api/users/{userID}/tasks", h.addTask)
	mux.HandleFunc("GET /api/users/{userID}/tasks/{taskID}", h.getTask)
	mux.HandleFunc("PATCH /api/users/{userID}/tasks/{taskID}", h.updateTask)
	mux.HandleFunc("DELETE /api/users/{userID}/tasks/{taskID}", h.deleteTask)

	// User routed task lists (work list, slack list, and top-3 combined)
	mux.HandleFunc("GET /api/users/{userID}/task-lists", h.getTaskLists)
	mux.HandleFunc("GET /api/users/{userID}/task-lists/work", h.getWorkList)
	mux.HandleFunc("GET /api/users/{userID}/task-lists/slack", h.getSlackList)
	mux.HandleFunc("GET /api/users/{userID}/task-lists/top", h.getTopTasks)

	// Per-user unified settings (prompts, persona, context window, LLM params, and all 10 weights)
	mux.HandleFunc("GET /api/users/{userID}/settings", h.getUserSettings)
	mux.HandleFunc("PUT /api/users/{userID}/settings", h.updateUserSettings)
	mux.HandleFunc("PATCH /api/users/{userID}/settings", h.patchUserSettings)
	mux.HandleFunc("DELETE /api/users/{userID}/settings", h.resetUserSettings)

	// Per-user routing & priority weights (backwards-compatible view over user_settings)
	mux.HandleFunc("GET /api/users/{userID}/weights", h.getUserWeights)
	mux.HandleFunc("PUT /api/users/{userID}/weights", h.updateUserWeights)
	mux.HandleFunc("DELETE /api/users/{userID}/weights", h.resetUserWeights)

	// Live WebSocket streams for Waybar, desktop UI, and mobile clients
	mux.HandleFunc("GET /ws/top-tasks", h.wsDefaultTopTasks)
	mux.HandleFunc("GET /ws/users/{userID}/top-tasks", h.wsUserTopTasks)
	mux.HandleFunc("GET /ws/events", h.wsDefaultEvents)
	mux.HandleFunc("GET /ws/users/{userID}/events", h.wsUserEvents)

	// User calendar events
	mux.HandleFunc("GET /api/users/{userID}/events", h.getUserEvents)
	mux.HandleFunc("POST /api/users/{userID}/events", h.addEvent)
	mux.HandleFunc("GET /api/users/{userID}/events/{eventID}", h.getEvent)
	mux.HandleFunc("PATCH /api/users/{userID}/events/{eventID}", h.updateEvent)
	mux.HandleFunc("DELETE /api/users/{userID}/events/{eventID}", h.deleteEvent)

	return mux
}

type api struct {
	store Store
	lists *tasklist.Manager
	hub   *ws.Hub
}
