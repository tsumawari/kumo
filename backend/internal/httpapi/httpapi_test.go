package httpapi

import (
	"bufio"
	"bytes"
	"context"
	"encoding/binary"
	"encoding/json"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/store"
	"github.com/tsumawari/kumo/backend/internal/tasklist"
	"github.com/tsumawari/kumo/backend/internal/ws"
)

type memStore struct {
	nextID   int64
	users    map[int64]model.User
	tasks    map[int64]model.Task
	events   map[int64]model.CalendarEvent
	settings map[int64]model.UserSettings
}

func newMemStore() *memStore {
	return &memStore{
		users:    make(map[int64]model.User),
		tasks:    make(map[int64]model.Task),
		events:   make(map[int64]model.CalendarEvent),
		settings: make(map[int64]model.UserSettings),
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

func (m *memStore) GetUserTasksInRange(_ context.Context, userID int64, from, to time.Time) ([]model.Task, error) {
	if _, ok := m.users[userID]; !ok {
		return nil, store.ErrNotFound
	}
	out := make([]model.Task, 0)
	for _, t := range m.tasks {
		if t.UserID != userID {
			continue
		}
		inDeadline := !t.Deadline.Before(from) && !t.Deadline.After(to)
		inCreated := !t.CreatedAt.IsZero() && !t.CreatedAt.Before(from) && !t.CreatedAt.After(to)
		if inDeadline || inCreated {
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

func (m *memStore) GetUserEventsInRange(_ context.Context, userID int64, from, to time.Time) ([]model.CalendarEvent, error) {
	if _, ok := m.users[userID]; !ok {
		return nil, store.ErrNotFound
	}
	out := make([]model.CalendarEvent, 0)
	for _, e := range m.events {
		if e.UserID != userID {
			continue
		}
		if !e.EndTime.Before(from) && !e.StartTime.After(to) {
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

func (m *memStore) GetUserWeights(_ context.Context, userID int64) (model.UserWeights, error) {
	s, ok := m.settings[userID]
	if !ok {
		return model.UserWeights{}, store.ErrNotFound
	}
	return s.Weights(), nil
}

func (m *memStore) UpsertUserWeights(_ context.Context, userID int64, in model.UserWeights) (model.UserWeights, error) {
	if _, ok := m.users[userID]; !ok {
		return model.UserWeights{}, store.ErrNotFound
	}
	if err := in.Validate(); err != nil {
		return model.UserWeights{}, err
	}
	cur, ok := m.settings[userID]
	if !ok {
		cur = defaultSettingsFor(userID)
	}
	cur.ImportanceWeight = in.ImportanceWeight
	cur.TimeOfWorkWeight = in.TimeOfWorkWeight
	cur.DeadlineWeight = in.DeadlineWeight
	cur.ThreshWork = in.ThreshWork
	cur.ImportanceExponent = in.ImportanceExponent
	cur.PressureComponent = in.PressureComponent
	cur.DeadlineBuffer = in.DeadlineBuffer
	cur.EnjoymentWeight = in.EnjoymentWeight
	cur.SlackDeadlineWeight = in.SlackDeadlineWeight
	cur.DeadlineCap = in.DeadlineCap
	cur.UpdatedAt = time.Now().UTC()
	m.settings[userID] = cur
	return cur.Weights(), nil
}

func (m *memStore) ResetUserWeights(_ context.Context, userID int64) error {
	if _, ok := m.users[userID]; !ok {
		return store.ErrNotFound
	}
	cur, ok := m.settings[userID]
	if !ok {
		return nil
	}
	def := tasklist.DefaultUserWeights(userID)
	cur.ImportanceWeight = def.ImportanceWeight
	cur.TimeOfWorkWeight = def.TimeOfWorkWeight
	cur.DeadlineWeight = def.DeadlineWeight
	cur.ThreshWork = def.ThreshWork
	cur.ImportanceExponent = def.ImportanceExponent
	cur.PressureComponent = def.PressureComponent
	cur.DeadlineBuffer = def.DeadlineBuffer
	cur.EnjoymentWeight = def.EnjoymentWeight
	cur.SlackDeadlineWeight = def.SlackDeadlineWeight
	cur.DeadlineCap = def.DeadlineCap
	m.settings[userID] = cur
	return nil
}

func (m *memStore) GetUserSettings(_ context.Context, userID int64) (model.UserSettings, error) {
	s, ok := m.settings[userID]
	if !ok {
		return model.UserSettings{}, store.ErrNotFound
	}
	return s, nil
}

func (m *memStore) UpsertUserSettings(_ context.Context, userID int64, in model.UserSettings) (model.UserSettings, error) {
	if _, ok := m.users[userID]; !ok {
		return model.UserSettings{}, store.ErrNotFound
	}
	if err := in.Validate(); err != nil {
		return model.UserSettings{}, err
	}
	in.UserID = userID
	in.UpdatedAt = time.Now().UTC()
	m.settings[userID] = in
	return in, nil
}

func (m *memStore) PatchUserSettings(_ context.Context, userID int64, defaults model.UserSettings, patch model.UpdateSettingsInput) (model.UserSettings, error) {
	if _, ok := m.users[userID]; !ok {
		return model.UserSettings{}, store.ErrNotFound
	}
	cur, ok := m.settings[userID]
	if !ok {
		cur = defaults
		cur.UserID = userID
	}
	merged := cur.ApplyPatch(patch)
	if err := merged.Validate(); err != nil {
		return model.UserSettings{}, err
	}
	merged.UpdatedAt = time.Now().UTC()
	m.settings[userID] = merged
	return merged, nil
}

func (m *memStore) ResetUserSettings(_ context.Context, userID int64) error {
	if _, ok := m.users[userID]; !ok {
		return store.ErrNotFound
	}
	delete(m.settings, userID)
	return nil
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
		"enjoyment":       8,
		"priority":        9,
		"work_time_hours": 1.0,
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

func TestTaskListsAutoSortOnTaskMutations(t *testing.T) {
	now := time.Date(2026, 12, 24, 12, 0, 0, 0, time.UTC)
	ms := newMemStore()
	r := tasklist.NewRouter()
	r.Now = func() time.Time { return now }
	router := NewRouterWithTaskLists(ms, tasklist.NewManager(ms, r))

	// Create user (ID 1)
	rec := doReq(t, router, http.MethodPost, "/api/users", map[string]any{
		"name":  "Fabio",
		"email": "fabio@kumo.dev",
	})
	if rec.Code != http.StatusCreated {
		t.Fatalf("create user status=%d body=%s", rec.Code, rec.Body.String())
	}

	// Add urgent task (ID 2) -> work list
	rec = doReq(t, router, http.MethodPost, "/api/users/1/tasks", map[string]any{
		"title":             "Urgent deliverable",
		"category":          "Work",
		"deadline":          now.Add(4 * time.Hour).Format(time.RFC3339),
		"enjoyment":       4,
		"priority":        9,
		"work_time_hours": 2.0,
	})
	if rec.Code != http.StatusCreated {
		t.Fatalf("add work task status=%d body=%s", rec.Code, rec.Body.String())
	}

	// Add distant low-priority task (ID 3) -> slack list
	rec = doReq(t, router, http.MethodPost, "/api/users/1/tasks", map[string]any{
		"title":             "Read articles",
		"category":          "Personal",
		"deadline":          now.Add(120 * time.Hour).Format(time.RFC3339),
		"enjoyment":       9,
		"priority":        2,
		"work_time_hours": 0.5,
	})
	if rec.Code != http.StatusCreated {
		t.Fatalf("add slack task status=%d body=%s", rec.Code, rec.Body.String())
	}

	// Verify combined endpoint
	rec = doReq(t, router, http.MethodGet, "/api/users/1/task-lists", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("get task-lists status=%d body=%s", rec.Code, rec.Body.String())
	}
	var lists tasklist.TaskLists
	if err := json.Unmarshal(rec.Body.Bytes(), &lists); err != nil {
		t.Fatalf("decode task-lists: %v", err)
	}
	if len(lists.WorkList) != 1 || lists.WorkList[0].Task.Title != "Urgent deliverable" {
		t.Fatalf("unexpected work_list: %+v", lists.WorkList)
	}
	if len(lists.SlackList) != 1 || lists.SlackList[0].Task.Title != "Read articles" {
		t.Fatalf("unexpected slack_list: %+v", lists.SlackList)
	}

	// Verify individual work & slack endpoints
	rec = doReq(t, router, http.MethodGet, "/api/users/1/task-lists/work", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("get work list status=%d", rec.Code)
	}
	var work []tasklist.ScoredTask
	_ = json.Unmarshal(rec.Body.Bytes(), &work)
	if len(work) != 1 || work[0].List != tasklist.ListWork {
		t.Fatalf("unexpected /work response: %+v", work)
	}

	rec = doReq(t, router, http.MethodGet, "/api/users/1/task-lists/slack", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("get slack list status=%d", rec.Code)
	}
	var slack []tasklist.ScoredTask
	_ = json.Unmarshal(rec.Body.Bytes(), &slack)
	if len(slack) != 1 || slack[0].List != tasklist.ListSlack {
		t.Fatalf("unexpected /slack response: %+v", slack)
	}

	// Deleting task 2 must immediately re-sort so work_list becomes empty
	rec = doReq(t, router, http.MethodDelete, "/api/users/1/tasks/2", nil)
	if rec.Code != http.StatusNoContent {
		t.Fatalf("delete task status=%d", rec.Code)
	}
	rec = doReq(t, router, http.MethodGet, "/api/users/1/task-lists", nil)
	_ = json.Unmarshal(rec.Body.Bytes(), &lists)
	if len(lists.WorkList) != 0 || len(lists.SlackList) != 1 {
		t.Fatalf("expected work_list=0 slack_list=1 after delete, got work=%d slack=%d", len(lists.WorkList), len(lists.SlackList))
	}
}

func TestTasksAndEventsDateRangeFiltering(t *testing.T) {
	now := time.Date(2026, 12, 24, 12, 0, 0, 0, time.UTC)
	router := NewRouter(newMemStore())

	doReq(t, router, http.MethodPost, "/api/users", map[string]any{"name": "Fabio", "email": "fabio@kumo.dev"})

	// Task inside +30d window and task outside (+60d)
	doReq(t, router, http.MethodPost, "/api/users/1/tasks", map[string]any{
		"title": "Soon task", "category": "Work", "deadline": now.Add(10 * 24 * time.Hour).Format(time.RFC3339),
		"enjoyment": 5, "priority": 7, "work_time_hours": 1.0,
	})
	doReq(t, router, http.MethodPost, "/api/users/1/tasks", map[string]any{
		"title": "Far task", "category": "Work", "deadline": now.Add(60 * 24 * time.Hour).Format(time.RFC3339),
		"enjoyment": 5, "priority": 4, "work_time_hours": 1.0,
	})

	// Event inside +30d window and event outside (+60d)
	doReq(t, router, http.MethodPost, "/api/users/1/events", map[string]any{
		"title": "Soon event", "category": "Work",
		"start_time": now.Add(5 * 24 * time.Hour).Format(time.RFC3339),
		"end_time":   now.Add(5*24*time.Hour + time.Hour).Format(time.RFC3339),
		"priority":   2,
	})
	doReq(t, router, http.MethodPost, "/api/users/1/events", map[string]any{
		"title": "Far event", "category": "Work",
		"start_time": now.Add(60 * 24 * time.Hour).Format(time.RFC3339),
		"end_time":   now.Add(60*24*time.Hour + time.Hour).Format(time.RFC3339),
		"priority":   1,
	})

	from := now.Add(-30 * 24 * time.Hour).Format(time.RFC3339)
	to := now.Add(30 * 24 * time.Hour).Format(time.RFC3339)

	rec := doReq(t, router, http.MethodGet, "/api/users/1/tasks?from="+from+"&to="+to, nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("tasks range status=%d body=%s", rec.Code, rec.Body.String())
	}
	var tasks []model.Task
	_ = json.Unmarshal(rec.Body.Bytes(), &tasks)
	if len(tasks) != 1 || tasks[0].Title != "Soon task" {
		t.Fatalf("expected only Soon task in 30d window, got %+v", tasks)
	}

	rec = doReq(t, router, http.MethodGet, "/api/users/1/events?from="+from+"&to="+to, nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("events range status=%d body=%s", rec.Code, rec.Body.String())
	}
	var events []model.CalendarEvent
	_ = json.Unmarshal(rec.Body.Bytes(), &events)
	if len(events) != 1 || events[0].Title != "Soon event" {
		t.Fatalf("expected only Soon event in 30d window, got %+v", events)
	}
}

func readServerWSFrame(t *testing.T, r *bufio.Reader) string {
	t.Helper()
	var hdr [2]byte
	if _, err := io.ReadFull(r, hdr[:]); err != nil {
		t.Fatalf("read ws header: %v", err)
	}
	length := uint64(hdr[1] & 0x7F)
	switch length {
	case 126:
		var ext [2]byte
		_, _ = io.ReadFull(r, ext[:])
		length = uint64(binary.BigEndian.Uint16(ext[:]))
	case 127:
		var ext [8]byte
		_, _ = io.ReadFull(r, ext[:])
		length = binary.BigEndian.Uint64(ext[:])
	}
	buf := make([]byte, length)
	if _, err := io.ReadFull(r, buf); err != nil {
		t.Fatalf("read ws payload: %v", err)
	}
	return string(buf)
}

func TestWebSocketPushesTopTasksOnConnectAndMutations(t *testing.T) {
	now := time.Date(2026, 12, 24, 12, 0, 0, 0, time.UTC)
	ms := newMemStore()
	r := tasklist.NewRouter()
	r.Now = func() time.Time { return now }
	srv := httptest.NewServer(NewRouterWithTaskLists(ms, tasklist.NewManager(ms, r)))
	defer srv.Close()

	// Create user 1
	resp, err := http.Post(srv.URL+"/api/users", "application/json", strings.NewReader(`{"name":"Fabio","email":"fabio@kumo.dev"}`))
	if err != nil || resp.StatusCode != http.StatusCreated {
		t.Fatalf("create user failed: err=%v resp=%v", err, resp)
	}
	_ = resp.Body.Close()

	// Connect raw WebSocket client to /ws/users/1/top-tasks
	addr := strings.TrimPrefix(srv.URL, "http://")
	conn, err := net.DialTimeout("tcp", addr, 2*time.Second)
	if err != nil {
		t.Fatalf("dial ws: %v", err)
	}
	defer conn.Close()
	_ = conn.SetDeadline(time.Now().Add(3 * time.Second))

	handshake := "GET /ws/users/1/top-tasks HTTP/1.1\r\n" +
		"Host: " + addr + "\r\n" +
		"Upgrade: websocket\r\n" +
		"Connection: Upgrade\r\n" +
		"Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n" +
		"Sec-WebSocket-Version: 13\r\n\r\n"
	if _, err := conn.Write([]byte(handshake)); err != nil {
		t.Fatalf("write handshake: %v", err)
	}

	br := bufio.NewReader(conn)
	statusLine, err := br.ReadString('\n')
	if err != nil || !strings.Contains(statusLine, "101") {
		t.Fatalf("expected 101 Switching Protocols, got %q err=%v", statusLine, err)
	}
	for {
		line, err := br.ReadString('\n')
		if err != nil {
			t.Fatalf("read header: %v", err)
		}
		if line == "\r\n" {
			break
		}
	}

	// 1. Initial frame should be empty top tasks
	var payload tasklist.TopTasksPayload
	if err := json.Unmarshal([]byte(readServerWSFrame(t, br)), &payload); err != nil {
		t.Fatalf("unmarshal initial frame: %v", err)
	}
	if len(payload.Tasks) != 0 {
		t.Fatalf("expected 0 initial tasks, got %d", len(payload.Tasks))
	}

	// 2. Adding a work task pushes an immediate WS update
	body := `{"title":"Finish essay","description":"Write conclusion","category":"School","deadline":"` +
		now.Add(4*time.Hour).Format(time.RFC3339) + `","enjoyment":4,"priority":9,"work_time_hours":2.0}`
	resp, err = http.Post(srv.URL+"/api/users/1/tasks", "application/json", strings.NewReader(body))
	if err != nil || resp.StatusCode != http.StatusCreated {
		t.Fatalf("add task failed: err=%v resp=%v", err, resp)
	}
	_ = resp.Body.Close()

	if err := json.Unmarshal([]byte(readServerWSFrame(t, br)), &payload); err != nil {
		t.Fatalf("unmarshal pushed frame: %v", err)
	}
	if len(payload.Tasks) != 1 || payload.Tasks[0].Task.Title != "Finish essay" ||
		payload.Tasks[0].Task.Description != "Write conclusion" || payload.Tasks[0].List != tasklist.ListWork {
		t.Fatalf("unexpected pushed top tasks: %+v", payload.Tasks)
	}
}

func TestWebSocketPushesEventsOnConnectAndMutations(t *testing.T) {
	srv := httptest.NewServer(NewRouter(newMemStore()))
	defer srv.Close()

	// Create user 1
	resp, err := http.Post(srv.URL+"/api/users", "application/json", strings.NewReader(`{"name":"Fabio","email":"fabio@kumo.dev"}`))
	if err != nil || resp.StatusCode != http.StatusCreated {
		t.Fatalf("create user failed: err=%v resp=%v", err, resp)
	}
	_ = resp.Body.Close()

	addr := strings.TrimPrefix(srv.URL, "http://")
	conn, err := net.DialTimeout("tcp", addr, 2*time.Second)
	if err != nil {
		t.Fatalf("dial ws: %v", err)
	}
	defer conn.Close()
	_ = conn.SetDeadline(time.Now().Add(3 * time.Second))

	handshake := "GET /ws/users/1/events HTTP/1.1\r\n" +
		"Host: " + addr + "\r\n" +
		"Upgrade: websocket\r\n" +
		"Connection: Upgrade\r\n" +
		"Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n" +
		"Sec-WebSocket-Version: 13\r\n\r\n"
	if _, err := conn.Write([]byte(handshake)); err != nil {
		t.Fatalf("write handshake: %v", err)
	}

	br := bufio.NewReader(conn)
	statusLine, err := br.ReadString('\n')
	if err != nil || !strings.Contains(statusLine, "101") {
		t.Fatalf("expected 101 Switching Protocols, got %q err=%v", statusLine, err)
	}
	for {
		line, err := br.ReadString('\n')
		if err != nil {
			t.Fatalf("read header: %v", err)
		}
		if line == "\r\n" {
			break
		}
	}

	// 1. Initial snapshot should be empty
	var payload ws.EventsPayload
	if err := json.Unmarshal([]byte(readServerWSFrame(t, br)), &payload); err != nil {
		t.Fatalf("unmarshal initial events frame: %v", err)
	}
	if len(payload.Events) != 0 {
		t.Fatalf("expected 0 initial events, got %d", len(payload.Events))
	}

	// 2. Adding an event pushes an immediate update
	evBody := `{"title":"Dentist","category":"Health","start_time":"2026-12-26T14:00:00Z","end_time":"2026-12-26T15:00:00Z","priority":3}`
	resp, err = http.Post(srv.URL+"/api/users/1/events", "application/json", strings.NewReader(evBody))
	if err != nil || resp.StatusCode != http.StatusCreated {
		t.Fatalf("add event failed: err=%v resp=%v", err, resp)
	}
	_ = resp.Body.Close()

	if err := json.Unmarshal([]byte(readServerWSFrame(t, br)), &payload); err != nil {
		t.Fatalf("unmarshal pushed events frame: %v", err)
	}
	if len(payload.Events) != 1 || payload.Events[0].Title != "Dentist" {
		t.Fatalf("unexpected pushed events: %+v", payload.Events)
	}

	// 3. Deleting the event pushes an empty list
	req, _ := http.NewRequest(http.MethodDelete, srv.URL+"/api/users/1/events/2", nil)
	resp, err = http.DefaultClient.Do(req)
	if err != nil || resp.StatusCode != http.StatusNoContent {
		t.Fatalf("delete event failed: err=%v resp=%v", err, resp)
	}
	_ = resp.Body.Close()

	if err := json.Unmarshal([]byte(readServerWSFrame(t, br)), &payload); err != nil {
		t.Fatalf("unmarshal post-delete events frame: %v", err)
	}
	if len(payload.Events) != 0 {
		t.Fatalf("expected 0 events after delete, got %d", len(payload.Events))
	}
}

func TestUserWeightsPersistenceAndRecalculation(t *testing.T) {
	now := time.Date(2026, 12, 24, 12, 0, 0, 0, time.UTC)
	ms := newMemStore()
	r := tasklist.NewRouter()
	r.Now = func() time.Time { return now }
	router := NewRouterWithTaskLists(ms, tasklist.NewManager(ms, r))

	doReq(t, router, http.MethodPost, "/api/users", map[string]any{"name": "Fabio", "email": "fabio@kumo.dev"})
	// Add a task with gate = 1.0*5 + 1.0*2 - 0.25*16 = +3.0 -> work list under default ThreshWork=0
	doReq(t, router, http.MethodPost, "/api/users/1/tasks", map[string]any{
		"title": "Mid task", "category": "Work", "deadline": now.Add(16 * time.Hour).Format(time.RFC3339),
		"enjoyment": 6, "priority": 5, "work_time_hours": 2.0,
	})

	// 1. GET /weights returns defaults
	rec := doReq(t, router, http.MethodGet, "/api/users/1/weights", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("get weights status=%d body=%s", rec.Code, rec.Body.String())
	}
	var w model.UserWeights
	_ = json.Unmarshal(rec.Body.Bytes(), &w)
	if w.ThreshWork != tasklist.ThreshWork || w.DeadlineCap != tasklist.DeadlineCap {
		t.Fatalf("expected defaults, got %+v", w)
	}

	// 2. Raising ThreshWork to 10.0 moves the task from work_list to slack_list immediately
	w.ThreshWork = 10.0
	rec = doReq(t, router, http.MethodPut, "/api/users/1/weights", w)
	if rec.Code != http.StatusOK {
		t.Fatalf("put weights status=%d body=%s", rec.Code, rec.Body.String())
	}
	rec = doReq(t, router, http.MethodGet, "/api/users/1/task-lists", nil)
	var lists tasklist.TaskLists
	_ = json.Unmarshal(rec.Body.Bytes(), &lists)
	if len(lists.WorkList) != 0 || len(lists.SlackList) != 1 {
		t.Fatalf("expected task moved to slack_list after raising thresh_work, got work=%d slack=%d", len(lists.WorkList), len(lists.SlackList))
	}

	// 3. DELETE /weights resets to defaults and moves task back to work_list
	rec = doReq(t, router, http.MethodDelete, "/api/users/1/weights", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("reset weights status=%d body=%s", rec.Code, rec.Body.String())
	}
	rec = doReq(t, router, http.MethodGet, "/api/users/1/task-lists", nil)
	_ = json.Unmarshal(rec.Body.Bytes(), &lists)
	if len(lists.WorkList) != 1 || len(lists.SlackList) != 0 {
		t.Fatalf("expected task back in work_list after reset, got work=%d slack=%d", len(lists.WorkList), len(lists.SlackList))
	}
}

func TestUserSettingsSyncAndWeightsInterop(t *testing.T) {
	ms := newMemStore()
	router := NewRouter(ms)
	doReq(t, router, http.MethodPost, "/api/users", map[string]any{"name": "Fabio", "email": "fabio@kumo.dev"})

	// 1. GET /settings returns defaults
	rec := doReq(t, router, http.MethodGet, "/api/users/1/settings", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("get settings status=%d body=%s", rec.Code, rec.Body.String())
	}
	var s model.UserSettings
	_ = json.Unmarshal(rec.Body.Bytes(), &s)
	if s.ContextPastDays != 3 || s.ContextFutureDays != 14 || s.MaxTokens != 1024 || s.DeadlineCap != 168.0 {
		t.Fatalf("unexpected defaults: %+v", s)
	}

	// 2. PATCH prompts & context window without touching weights
	rec = doReq(t, router, http.MethodPatch, "/api/users/1/settings", map[string]any{
		"description":         "Prefers concise bullet summaries.",
		"system_prompt_extra": "Always reply in English.",
		"context_past_days":   5,
		"last_auto_sync_date": "2026-12-26",
	})
	if rec.Code != http.StatusOK {
		t.Fatalf("patch settings status=%d body=%s", rec.Code, rec.Body.String())
	}

	// 3. Updating weights via /weights preserves prompts
	w := tasklist.DefaultUserWeights(1)
	w.ImportanceWeight = 2.5
	rec = doReq(t, router, http.MethodPut, "/api/users/1/weights", w)
	if rec.Code != http.StatusOK {
		t.Fatalf("put weights status=%d body=%s", rec.Code, rec.Body.String())
	}

	rec = doReq(t, router, http.MethodGet, "/api/users/1/settings", nil)
	_ = json.Unmarshal(rec.Body.Bytes(), &s)
	if s.Description != "Prefers concise bullet summaries." || s.SystemPromptExtra != "Always reply in English." || s.ImportanceWeight != 2.5 || s.LastAutoSyncDate != "2026-12-26" {
		t.Fatalf("expected prompts preserved alongside updated weight, got %+v", s)
	}

	// 4. DELETE /weights resets only weights, keeping prompts intact
	rec = doReq(t, router, http.MethodDelete, "/api/users/1/weights", nil)
	if rec.Code != http.StatusOK {
		t.Fatalf("reset weights status=%d body=%s", rec.Code, rec.Body.String())
	}
	rec = doReq(t, router, http.MethodGet, "/api/users/1/settings", nil)
	_ = json.Unmarshal(rec.Body.Bytes(), &s)
	if s.ImportanceWeight != tasklist.ImportanceWeight || s.Description != "Prefers concise bullet summaries." {
		t.Fatalf("expected weights reset and prompts preserved, got %+v", s)
	}

	// 5. Validation rejects out-of-range temperature
	rec = doReq(t, router, http.MethodPatch, "/api/users/1/settings", map[string]any{"temperature": 5.0})
	if rec.Code != http.StatusBadRequest {
		t.Fatalf("expected 400 for invalid temperature, got %d", rec.Code)
	}
}
