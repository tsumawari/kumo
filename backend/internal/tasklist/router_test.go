package tasklist

import (
	"context"
	"math"
	"testing"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
)

func almostEqual(a, b float64) bool {
	return math.Abs(a-b) < 1e-9
}

func TestGateScoreAndClassify(t *testing.T) {
	now := time.Date(2026, 12, 24, 12, 0, 0, 0, time.UTC)
	r := NewRouter()
	r.Now = func() time.Time { return now }

	// Urgent & important: priority=8, work=2h, deadline in 6h
	// gate = 1.0*8 + 1.0*2 - 0.25*6 = 8.5 > 0 -> work
	workTask := model.Task{
		ID:            1,
		UserID:        1,
		Title:         "Ship critical patch",
		Deadline:      now.Add(6 * time.Hour),
		Enjoyment:     5,
		Priority:      8,
		WorkTimeHours: 2.0,
	}
	listKind, gate := r.Classify(workTask, now)
	if !almostEqual(gate, 8.5) {
		t.Fatalf("expected gate 8.5, got %v", gate)
	}
	if listKind != ListWork {
		t.Fatalf("expected work list, got %q", listKind)
	}

	// Low priority & far deadline: priority=2, work=1h, deadline in 72h
	// gate = 1.0*2 + 1.0*1 - 0.25*72 = -15.0 < 0 -> slack
	slackTask := model.Task{
		ID:            2,
		UserID:        1,
		Title:         "Organize bookmarks",
		Deadline:      now.Add(72 * time.Hour),
		Enjoyment:     9,
		Priority:      2,
		WorkTimeHours: 1.0,
	}
	listKind, gate = r.Classify(slackTask, now)
	if !almostEqual(gate, -15.0) {
		t.Fatalf("expected gate -15.0, got %v", gate)
	}
	if listKind != ListSlack {
		t.Fatalf("expected slack list, got %q", listKind)
	}

	// Exactly on thresh_work: priority=3, work=1h, deadline in 16h
	// gate = 1.0*3 + 1.0*1 - 0.25*16 = 0.0 (not > ThreshWork) -> slack
	boundaryTask := model.Task{
		ID:            3,
		UserID:        1,
		Title:         "Boundary task",
		Deadline:      now.Add(16 * time.Hour),
		Enjoyment:     6,
		Priority:      3,
		WorkTimeHours: 1.0,
	}
	listKind, gate = r.Classify(boundaryTask, now)
	if !almostEqual(gate, 0.0) {
		t.Fatalf("expected gate 0.0, got %v", gate)
	}
	if listKind != ListSlack {
		t.Fatalf("expected boundary task with gate == ThreshWork to route to slack list, got %q", listKind)
	}

	// Overdue low-priority task: priority=1, work=0.5h, overdue by 2h (-2h)
	// gate = 1.0*1 + 1.0*0.5 - 0.25*(-2) = 2.0 > 0 -> work
	overdueTask := model.Task{
		ID:            4,
		UserID:        1,
		Title:         "Overdue chore",
		Deadline:      now.Add(-2 * time.Hour),
		Enjoyment:     2,
		Priority:      1,
		WorkTimeHours: 0.5,
	}
	listKind, gate = r.Classify(overdueTask, now)
	if !almostEqual(gate, 2.0) {
		t.Fatalf("expected gate 2.0, got %v", gate)
	}
	if listKind != ListWork {
		t.Fatalf("expected overdue task in work list, got %q", listKind)
	}
}

func TestWorkAndSlackPriorityFormulas(t *testing.T) {
	now := time.Date(2026, 12, 24, 12, 0, 0, 0, time.UTC)
	r := NewRouter()
	r.Now = func() time.Time { return now }

	// Work list formula:
	// (importance^ImportanceExponent) * ((T / (max(time_until_deadline, 0) + DeadlineBuffer))^PressureComponent)
	// priority=8, work=3h, due in 6h
	workTask := model.Task{
		ID:            10,
		UserID:        1,
		Title:         "Work task",
		Deadline:      now.Add(6 * time.Hour),
		Enjoyment:     4,
		Priority:      8,
		WorkTimeHours: 3.0,
	}
	wantWork := math.Pow(8, ImportanceExponent) * math.Pow(3.0/(6.0+DeadlineBuffer), PressureComponent)
	if got := r.WorkPriorityScore(workTask, now); !almostEqual(got, wantWork) {
		t.Fatalf("WorkPriorityScore mismatch: got %v, want %v", got, wantWork)
	}

	// Overdue work task clamps max(time_until_deadline, 0) to 0:
	// priority=5, work=2h, overdue by 4h -> denom = 0 + DeadlineBuffer
	overdueWork := model.Task{
		ID:            11,
		UserID:        1,
		Title:         "Overdue work task",
		Deadline:      now.Add(-4 * time.Hour),
		Enjoyment:     2,
		Priority:      5,
		WorkTimeHours: 2.0,
	}
	wantOverdue := math.Pow(5, ImportanceExponent) * math.Pow(2.0/DeadlineBuffer, PressureComponent)
	if got := r.WorkPriorityScore(overdueWork, now); !almostEqual(got, wantOverdue) {
		t.Fatalf("overdue WorkPriorityScore mismatch: got %v, want %v", got, wantOverdue)
	}

	// Slack list formula:
	// EnjoymentWeight*enjoyment + ImportanceWeight*importance + SlackDeadlineWeight*clamp(1 - time_until_deadline/DeadlineCap, 0, 1)
	// Case 1: within DeadlineCap (due in 84h -> 1 - 84/168 = 0.5)
	slackMid := model.Task{
		ID:            20,
		UserID:        1,
		Title:         "Slack mid",
		Deadline:      now.Add(84 * time.Hour),
		Enjoyment:     7,
		Priority:      3,
		WorkTimeHours: 1.0,
	}
	wantSlackMid := EnjoymentWeight*7 + ImportanceWeight*3 + SlackDeadlineWeight*(1.0-84.0/DeadlineCap)
	if got := r.SlackPriorityScore(slackMid, now); !almostEqual(got, wantSlackMid) {
		t.Fatalf("SlackPriorityScore (mid) mismatch: got %v, want %v", got, wantSlackMid)
	}

	// Case 2: beyond DeadlineCap (due in 300h -> clamp to 0)
	slackFar := model.Task{
		ID:            21,
		UserID:        1,
		Title:         "Slack far",
		Deadline:      now.Add(300 * time.Hour),
		Enjoyment:     9,
		Priority:      2,
		WorkTimeHours: 1.0,
	}
	wantSlackFar := EnjoymentWeight*9 + ImportanceWeight*2
	if got := r.SlackPriorityScore(slackFar, now); !almostEqual(got, wantSlackFar) {
		t.Fatalf("SlackPriorityScore (far) mismatch: got %v, want %v", got, wantSlackFar)
	}

	// Case 3: overdue (time_until_deadline < 0 -> clamp to 1)
	slackOverdue := model.Task{
		ID:            22,
		UserID:        1,
		Title:         "Slack overdue",
		Deadline:      now.Add(-5 * time.Hour),
		Enjoyment:     4,
		Priority:      2,
		WorkTimeHours: 0.5,
	}
	wantSlackOverdue := EnjoymentWeight*4 + ImportanceWeight*2 + SlackDeadlineWeight*1.0
	if got := r.SlackPriorityScore(slackOverdue, now); !almostEqual(got, wantSlackOverdue) {
		t.Fatalf("SlackPriorityScore (overdue) mismatch: got %v, want %v", got, wantSlackOverdue)
	}

	// End-to-end Route sorts using the real default formulas (no custom overrides):
	lists := r.Route(1, []model.Task{workTask, overdueWork, slackMid, slackFar})
	if len(lists.WorkList) != 2 || lists.WorkList[0].Task.ID != overdueWork.ID || lists.WorkList[1].Task.ID != workTask.ID {
		t.Fatalf("unexpected default work list ordering: %+v", lists.WorkList)
	}
	if len(lists.SlackList) != 2 || lists.SlackList[0].Task.ID != slackMid.ID || lists.SlackList[1].Task.ID != slackFar.ID {
		t.Fatalf("unexpected default slack list ordering: %+v", lists.SlackList)
	}
}

func TestRouteSkipsFinishedAndUsesCustomPriorityFuncs(t *testing.T) {
	now := time.Date(2026, 12, 24, 12, 0, 0, 0, time.UTC)
	r := NewRouter()
	r.Now = func() time.Time { return now }
	// Plug custom priority functions to verify the sorting hooks work cleanly.
	r.WorkPriority = func(task model.Task, _ float64, _ time.Time) float64 {
		return float64(task.Priority)
	}
	r.SlackPriority = func(task model.Task, _ float64, _ time.Time) float64 {
		return float64(task.Enjoyment)
	}

	tasks := []model.Task{
		{ID: 1, UserID: 7, Title: "Work low prio", Deadline: now.Add(1 * time.Hour), Enjoyment: 3, Priority: 5, WorkTimeHours: 1.0},
		{ID: 2, UserID: 7, Title: "Work high prio", Deadline: now.Add(2 * time.Hour), Enjoyment: 4, Priority: 9, WorkTimeHours: 1.0},
		{ID: 3, UserID: 7, Title: "Slack boring", Deadline: now.Add(100 * time.Hour), Enjoyment: 2, Priority: 1, WorkTimeHours: 0.5},
		{ID: 4, UserID: 7, Title: "Slack fun", Deadline: now.Add(120 * time.Hour), Enjoyment: 10, Priority: 1, WorkTimeHours: 0.5},
		{ID: 5, UserID: 7, Title: "Finished urgent", Deadline: now.Add(1 * time.Hour), Enjoyment: 5, Priority: 10, WorkTimeHours: 1.0, Finished: true},
	}

	lists := r.Route(7, tasks)
	if lists.UserID != 7 {
		t.Fatalf("expected userID=7, got %d", lists.UserID)
	}
	if len(lists.WorkList) != 2 {
		t.Fatalf("expected 2 work tasks, got %d", len(lists.WorkList))
	}
	if lists.WorkList[0].Task.ID != 2 || lists.WorkList[1].Task.ID != 1 {
		t.Fatalf("unexpected work list order: %+v", lists.WorkList)
	}
	if len(lists.SlackList) != 2 {
		t.Fatalf("expected 2 slack tasks, got %d", len(lists.SlackList))
	}
	if lists.SlackList[0].Task.ID != 4 || lists.SlackList[1].Task.ID != 3 {
		t.Fatalf("unexpected slack list order: %+v", lists.SlackList)
	}
}

type fakeTaskFetcher struct {
	tasksByUser map[int64][]model.Task
	calls       int
}

func (f *fakeTaskFetcher) GetUserTasks(_ context.Context, userID int64) ([]model.Task, error) {
	f.calls++
	return f.tasksByUser[userID], nil
}

func TestManagerCachesAndRefreshesOnChanges(t *testing.T) {
	now := time.Date(2026, 12, 24, 12, 0, 0, 0, time.UTC)
	r := NewRouter()
	r.Now = func() time.Time { return now }

	fetcher := &fakeTaskFetcher{
		tasksByUser: map[int64][]model.Task{
			1: {
				{ID: 1, UserID: 1, Title: "Urgent", Deadline: now.Add(2 * time.Hour), Enjoyment: 5, Priority: 8, WorkTimeHours: 1.0},
			},
		},
	}
	mgr := NewManager(fetcher, r)

	// First Get computes from fetcher and caches.
	lists, err := mgr.Get(context.Background(), 1)
	if err != nil {
		t.Fatalf("Get failed: %v", err)
	}
	if len(lists.WorkList) != 1 || len(lists.SlackList) != 0 || fetcher.calls != 1 {
		t.Fatalf("unexpected initial lists=%+v calls=%d", lists, fetcher.calls)
	}

	// Second Get uses cache without hitting fetcher again.
	if _, err := mgr.Get(context.Background(), 1); err != nil {
		t.Fatalf("cached Get failed: %v", err)
	}
	if fetcher.calls != 1 {
		t.Fatalf("expected 1 fetcher call on cached Get, got %d", fetcher.calls)
	}

	// Add a slack task and Refresh -> recomputes both lists.
	fetcher.tasksByUser[1] = append(fetcher.tasksByUser[1], model.Task{
		ID: 2, UserID: 1, Title: "Later", Deadline: now.Add(96 * time.Hour), Enjoyment: 8, Priority: 2, WorkTimeHours: 0.5,
	})
	lists, err = mgr.Refresh(context.Background(), 1)
	if err != nil {
		t.Fatalf("Refresh failed: %v", err)
	}
	if len(lists.WorkList) != 1 || len(lists.SlackList) != 1 || fetcher.calls != 2 {
		t.Fatalf("unexpected refreshed lists=%+v calls=%d", lists, fetcher.calls)
	}

	// Invalidate forces next Get to re-fetch.
	mgr.Invalidate(1)
	if _, err := mgr.Get(context.Background(), 1); err != nil {
		t.Fatalf("Get after Invalidate failed: %v", err)
	}
	if fetcher.calls != 3 {
		t.Fatalf("expected 3 fetcher calls after Invalidate, got %d", fetcher.calls)
	}
}

func TestTopTasksWorkFirstThenSlackBackfill(t *testing.T) {
	lists := TaskLists{
		UserID: 1,
		WorkList: []ScoredTask{
			{Task: model.Task{ID: 1, Title: "W1"}, List: ListWork},
		},
		SlackList: []ScoredTask{
			{Task: model.Task{ID: 2, Title: "S1"}, List: ListSlack},
			{Task: model.Task{ID: 3, Title: "S2"}, List: ListSlack},
			{Task: model.Task{ID: 4, Title: "S3"}, List: ListSlack},
		},
	}

	top := TopTasks(lists, TopTasksLimit)
	if len(top.Tasks) != 3 {
		t.Fatalf("expected 3 top tasks, got %d", len(top.Tasks))
	}
	if top.Tasks[0].Task.ID != 1 || top.Tasks[0].List != ListWork ||
		top.Tasks[1].Task.ID != 2 || top.Tasks[1].List != ListSlack ||
		top.Tasks[2].Task.ID != 3 || top.Tasks[2].List != ListSlack {
		t.Fatalf("unexpected top tasks order: %+v", top.Tasks)
	}

	// When WorkList has >= 3, SlackList is not included.
	lists.WorkList = append(lists.WorkList,
		ScoredTask{Task: model.Task{ID: 5, Title: "W2"}, List: ListWork},
		ScoredTask{Task: model.Task{ID: 6, Title: "W3"}, List: ListWork},
		ScoredTask{Task: model.Task{ID: 7, Title: "W4"}, List: ListWork},
	)
	top = TopTasks(lists, TopTasksLimit)
	if len(top.Tasks) != 3 || top.Tasks[0].Task.ID != 1 || top.Tasks[1].Task.ID != 5 || top.Tasks[2].Task.ID != 6 {
		t.Fatalf("expected top 3 from work list only, got %+v", top.Tasks)
	}
}
