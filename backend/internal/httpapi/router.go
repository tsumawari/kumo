package httpapi

import (
	"context"
	"net/http"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/tasklist"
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
}

// NewRouter registers all Kumo REST endpoints on a standard http.ServeMux.
func NewRouter(s Store) http.Handler {
	return NewRouterWithTaskLists(s, tasklist.NewManager(s, nil))
}

// NewRouterWithTaskLists registers all REST endpoints using an explicit tasklist.Manager.
func NewRouterWithTaskLists(s Store, lists *tasklist.Manager) http.Handler {
	if lists == nil {
		lists = tasklist.NewManager(s, nil)
	}
	mux := http.NewServeMux()
	h := &api{store: s, lists: lists}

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

	// User routed task lists (work list & slack list)
	mux.HandleFunc("GET /api/users/{userID}/task-lists", h.getTaskLists)
	mux.HandleFunc("GET /api/users/{userID}/task-lists/work", h.getWorkList)
	mux.HandleFunc("GET /api/users/{userID}/task-lists/slack", h.getSlackList)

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
}
