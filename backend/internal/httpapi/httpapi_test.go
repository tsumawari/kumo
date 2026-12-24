package httpapi

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/store"
)

type memStore struct {
	nextID int64
	users  map[int64]model.User
	tasks  map[int64]model.Task
	events map[int64]model.CalendarEvent
}

func newMemStore() *memStore {
	return &memStore{
		users:  make(map[int64]model.User),
		tasks:  make(map[int64]model.Task),
		events: make(map[int64]model.CalendarEvent),
	}
}

func (m *memStore) CreateUser(_ context.Context, in model.CreateUserInput) (model.User, error) {
	if err := in.Validate(); err != nil {
		return model.User{}, err
	}
	m.nextID++
	u := model.User{ID: m.nextID, Name: in.Name, Email: in.Email, CreatedAt: time.Now(), UpdatedAt: time.Now()}
	m.users[u.ID] = u
	return u, nil
}

func (m *memStore) GetUser(_ context.Context, userID int64) (model.User, error) {
	u, ok := m.users[userID]
	if !ok {
		return model.User{}, store.ErrNotFound
	}
	return u, nil
}

func (m *memStore) ListUsers(_ context.Context) ([]model.User, error) {
	out := make([]model.User, 0, len(m.users))
	for _, u := range m.users {
		out = append(out, u)
	}
	return out, nil
}

func (m *memStore) DeleteUser(_ context.Context, userID int64) error {
	if _, ok := m.users[userID]; !ok {
		return store.ErrNotFound
	}
	delete(m.users, userID)
	return nil
}

func (m *memStore) GetUserTasks(_ context.Context, userID int64) ([]model.Task, error) {
	if _, ok := m.users[userID]; !ok {
		return nil, store.ErrNotFound
	}
	out := make([]model.Task, 0)
	for _, t := range m.tasks {
		if t.UserID == userID {
			out = append(out, t)
		}
	}
	return out, nil
}

func (m *memStore) GetTask(_ context.Context, userID, taskID int64) (model.Task, error) {
	t, ok := m.tasks[taskID]
	if !ok || t.UserID != userID {
		return model.Task{}, store.ErrNotFound
	}
	return t, nil
}

func (m *memStore) AddTask(_ context.Context, userID int64, in model.CreateTaskInput) (model.Task, error) {
	if _, ok := m.users[userID]; !ok {
		return model.Task{}, store.ErrNotFound
	}
	task, err := in.ToTask(userID)
	if err != nil {
		return model.Task{}, err
	}
	m.nextID++
	task.ID = m.nextID
	m.tasks[task.ID] = task
	return task, nil
}

func (m *memStore) DeleteTask(_ context.Context, userID, taskID int64) error {
	t, ok := m.tasks[taskID]
	if !ok || t.UserID != userID {
		return store.ErrNotFound
	}
	delete(m.tasks, taskID)
	return nil
}

func (m *memStore) UpdateTask(_ context.Context, userID, taskID int64, patch model.UpdateTaskInput) (model.Task, error) {
	t, ok := m.tasks[taskID]
	if !ok || t.UserID != userID {
		return model.Task{}, store.ErrNotFound
	}
	if err := patch.Apply(&t); err != nil {
		return model.Task{}, err
	}
	m.tasks[taskID] = t
	return t, nil
}

func (m *memStore) GetUserEvents(_ context.Context, userID int64) ([]model.CalendarEvent, error) {
	if _, ok := m.users[userID]; !ok {
		return nil, store.ErrNotFound
	}
	out := make([]model.CalendarEvent, 0)
	for _, e := range m.events {
		if e.UserID == userID {
			out = append(out, e)
		}
	}
	return out, nil
}

func (m *memStore) GetEvent(_ context.Context, userID, eventID int64) (model.CalendarEvent, error) {
	e, ok := m.events[eventID]
	if !ok || e.UserID != userID {
		return model.CalendarEvent{}, store.ErrNotFound
	}
	return e, nil
}

func (m *memStore) AddEvent(_ context.Context, userID int64, in model.CreateEventInput) (model.CalendarEvent, error) {
	if _, ok := m.users[userID]; !ok {
		return model.CalendarEvent{}, store.ErrNotFound
	}
	ev, err := in.ToEvent(userID)
	if err != nil {
		return model.CalendarEvent{}, err
	}
	m.nextID++
	ev.ID = m.nextID
	m.events[ev.ID] = ev
	return ev, nil
}

func (m *memStore) DeleteEvent(_ context.Context, userID, eventID int64) error {
	e, ok := m.events[eventID]
	if !ok || e.UserID != userID {
		return store.ErrNotFound
	}
	delete(m.events, eventID)
	return nil
}

func (m *memStore) UpdateEvent(_ context.Context, userID, eventID int64, patch model.UpdateEventInput) (model.CalendarEvent, error) {
	e, ok := m.events[eventID]
	if !ok || e.UserID != userID {
		return model.CalendarEvent{}, store.ErrNotFound
	}
	if err := patch.Apply(&e); err != nil {
		return model.CalendarEvent{}, err
	}
	m.events[eventID] = e
	return e, nil
}

func doReq(t *testing.T, router http.Handler, method, path string, body any) *httptest.ResponseRecorder {
	t.Helper()
	var buf bytes.Buffer
	if body != nil {
		if err := json.NewEncoder(&buf).Encode(body); err != nil {
			t.Fatalf("encode body: %v", err)
		}
	}
	req := httptest.NewRequest(method, path, &buf)
	rec := httptest.NewRecorder()
	router.ServeHTTP(rec, req)
	return rec
}

func TestUserTasksAndEventsFlow(t *testing.T) {
	router := NewRouter(newMemStore())

	// 1. Create user
	rec := doReq(t, router, http.MethodPost, "/api/users", map[string]any{
		"name":  "Fabio",
		"email": "fabio@kumo.dev",
	})
	if rec.Code != http.StatusCreated {
		t.Fatalf("create user status=%d body=%s", rec.Code, rec.Body.String())
	}

	// 2. Add task for user 1
	rec = doReq(t, router, http.MethodPost, "/api/users/1/tasks", map[string]any{
		"title":             "Build Go backend",
		"category":          "Work",
		"deadline":          "2026-12-25T18:00:00Z",
		"enjoyment":         8,
		"priority":          9,
		"work_time_seconds": 3600,
	})
	if rec.Code != http.StatusCreated {
		t.Fatalf("add task status=%d body=%s", rec.Code, rec.Body.String())
	}
	var task model.Task
	_ = json.Unmarshal(rec.Body.Bytes(), &task)
	if task.Finished || task.UserID != 1 {
		t.Fatalf("unexpected task: %+v", task)
	}

	// 3. Edit task attributes
	rec = doReq(t, router, http.MethodPatch, "/api/users/1/tasks/2", map[string]any{
		"category": "Backend",
		"priority": 10,
		"finished": true,
	})
	if rec.Code != http.StatusOK {
		t.Fatalf("update task status=%d body=%s", rec.Code, rec.Body.String())
	}
	_ = json.Unmarshal(rec.Body.Bytes(), &task)
	if !task.Finished || task.Category != "Backend" || task.Priority != 10 {
		t.Fatalf("task not updated: %+v", task)
	}

	// 4. Get user tasks
	rec = doReq(t, router, http.MethodGet, "/api/users/1/tasks", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("list tasks status=%d", rec.Code)
	}

	// 5. Add event for user 1
	rec = doReq(t, router, http.MethodPost, "/api/users/1/events", map[string]any{
		"title":      "Design sync",
		"category":   "Work",
		"start_time": "2026-12-24T14:00:00Z",
		"end_time":   "2026-12-24T15:30:00Z",
		"priority":   2,
	})
	if rec.Code != http.StatusCreated {
		t.Fatalf("add event status=%d body=%s", rec.Code, rec.Body.String())
	}
	var ev model.CalendarEvent
	_ = json.Unmarshal(rec.Body.Bytes(), &ev)
	if ev.UserID != 1 || ev.Priority != 2 {
		t.Fatalf("unexpected event: %+v", ev)
	}

	// 6. Edit event attributes
	rec = doReq(t, router, http.MethodPatch, "/api/users/1/events/3", map[string]any{
		"title":    "Architecture sync",
		"priority": 3,
	})
	if rec.Code != http.StatusOK {
		t.Fatalf("update event status=%d body=%s", rec.Code, rec.Body.String())
	}

	// 7. Get user events
	rec = doReq(t, router, http.MethodGet, "/api/users/1/events", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("list events status=%d", rec.Code)
	}

	// 8. Delete task
	rec = doReq(t, router, http.MethodDelete, "/api/users/1/tasks/2", nil)
	if rec.Code != http.StatusNoContent {
		t.Fatalf("delete task status=%d", rec.Code)
	}
}
