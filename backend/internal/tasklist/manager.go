package tasklist

import (
	"context"
	"sync"

	"github.com/tsumawari/kumo/backend/internal/model"
)

// TaskFetcher retrieves all persisted tasks for a user.
type TaskFetcher interface {
	GetUserTasks(ctx context.Context, userID int64) ([]model.Task, error)
}

// WeightsFetcher is optionally implemented by stores that persist per-user weights.
type WeightsFetcher interface {
	GetUserWeights(ctx context.Context, userID int64) (model.UserWeights, error)
}

// Manager maintains each user's routed work list and slack list, recomputing
// and sorting them whenever a user's task set changes.
type Manager struct {
	fetcher TaskFetcher
	router  *Router

	mu    sync.RWMutex
	lists map[int64]TaskLists
}

// NewManager creates a Manager backed by fetcher and router.
// If router is nil, NewRouter() is used.
func NewManager(fetcher TaskFetcher, router *Router) *Manager {
	if router == nil {
		router = NewRouter()
	}
	return &Manager{
		fetcher: fetcher,
		router:  router,
		lists:   make(map[int64]TaskLists),
	}
}

// Refresh reloads userID's tasks (and any persisted custom weights) from storage,
// routes them into work and slack lists, sorts both lists, and stores the snapshot.
func (m *Manager) Refresh(ctx context.Context, userID int64) (TaskLists, error) {
	tasks, err := m.fetcher.GetUserTasks(ctx, userID)
	if err != nil {
		return TaskLists{}, err
	}

	router := m.router
	if wf, ok := m.fetcher.(WeightsFetcher); ok {
		if custom, err := wf.GetUserWeights(ctx, userID); err == nil {
			gw, pw := SplitUserWeights(custom)
			rCopy := *m.router
			rCopy.Weights = gw
			rCopy.PriorityWeights = pw
			router = &rCopy
		}
	}

	routed := router.Route(userID, tasks)

	m.mu.Lock()
	m.lists[userID] = cloneTaskLists(routed)
	m.mu.Unlock()

	return routed, nil
}

// Get returns the user's current work and slack lists, computing them on first
// access if not yet cached.
func (m *Manager) Get(ctx context.Context, userID int64) (TaskLists, error) {
	m.mu.RLock()
	cached, ok := m.lists[userID]
	m.mu.RUnlock()
	if ok {
		return cloneTaskLists(cached), nil
	}
	return m.Refresh(ctx, userID)
}

// Invalidate drops any cached lists for userID.
func (m *Manager) Invalidate(userID int64) {
	m.mu.Lock()
	delete(m.lists, userID)
	m.mu.Unlock()
}

func cloneTaskLists(src TaskLists) TaskLists {
	workCopy := make([]ScoredTask, len(src.WorkList))
	copy(workCopy, src.WorkList)
	slackCopy := make([]ScoredTask, len(src.SlackList))
	copy(slackCopy, src.SlackList)
	return TaskLists{
		UserID:    src.UserID,
		WorkList:  workCopy,
		SlackList: slackCopy,
		UpdatedAt: src.UpdatedAt,
	}
}
