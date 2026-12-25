package tasklist

import (
	"math"
	"sort"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
)

// ListKind identifies which sorted list a task was routed to.
type ListKind string

const (
	ListWork  ListKind = "work"
	ListSlack ListKind = "slack"
)

// ScoredTask wraps a domain Task with its gate evaluation, target list, and
// list-specific priority score.
type ScoredTask struct {
	Task          model.Task `json:"task"`
	List          ListKind   `json:"list"`
	Gate          float64    `json:"gate"`
	PriorityScore float64    `json:"priority_score"`
}

// TaskLists holds a user's routed and sorted work list and slack list.
type TaskLists struct {
	UserID    int64        `json:"user_id"`
	WorkList  []ScoredTask `json:"work_list"`
	SlackList []ScoredTask `json:"slack_list"`
	UpdatedAt time.Time    `json:"updated_at"`
}

// TopTasksLimit is the default number of headline tasks pushed to Waybar/mobile.
const TopTasksLimit = 3

// TopTasksPayload is the compact top-N snapshot pushed over REST and WebSocket.
// Contains up to limit items from WorkList first, filling any remaining slots
// from SlackList in priority order.
type TopTasksPayload struct {
	UserID    int64        `json:"user_id"`
	Tasks     []ScoredTask `json:"tasks"`
	UpdatedAt time.Time    `json:"updated_at"`
}

// TopTasks selects up to limit highest-priority tasks: WorkList items first,
// backfilling from SlackList when WorkList has fewer than limit tasks.
func TopTasks(lists TaskLists, limit int) TopTasksPayload {
	if limit <= 0 {
		limit = TopTasksLimit
	}
	top := make([]ScoredTask, 0, limit)
	for _, item := range lists.WorkList {
		if len(top) >= limit {
			break
		}
		top = append(top, item)
	}
	for _, item := range lists.SlackList {
		if len(top) >= limit {
			break
		}
		top = append(top, item)
	}
	return TopTasksPayload{
		UserID:    lists.UserID,
		Tasks:     top,
		UpdatedAt: lists.UpdatedAt,
	}
}

// PriorityFunc computes the ordering score for a task inside either the work
// list or the slack list. Higher scores sort earlier in the list.
type PriorityFunc func(task model.Task, gate float64, now time.Time) float64

// Router classifies tasks into the work list or slack list using the gate
// function and sorts each list using its configured priority formula.
type Router struct {
	Weights         GateWeights
	PriorityWeights PriorityWeights
	// Optional overrides; when nil, Route uses WorkPriorityScore / SlackPriorityScore.
	WorkPriority  PriorityFunc
	SlackPriority PriorityFunc
	Now           func() time.Time
}

// NewRouter creates a Router with the default constant gate and priority weights.
func NewRouter() *Router {
	return NewRouterWithWeights(DefaultGateWeights(), DefaultPriorityWeights())
}

// NewRouterWithWeights creates a Router with explicit gate and priority weights.
func NewRouterWithWeights(gateWeights GateWeights, priorityWeights PriorityWeights) *Router {
	return &Router{
		Weights:         gateWeights,
		PriorityWeights: priorityWeights,
		Now:             time.Now,
	}
}

func taskTimeMetrics(task model.Task, now time.Time) (workTimeHours, hoursUntilDeadline float64) {
	return task.WorkTimeHours, task.Deadline.Sub(now).Hours()
}

func clamp(v, lo, hi float64) float64 {
	return math.Max(lo, math.Min(hi, v))
}

// GateScore evaluates:
//
//	gate = ImportanceWeight * importance + TimeOfWorkWeight * workTimeHours - DeadlineWeight * timeUntilDeadlineHours
//
// where importance is task.Priority (1-10), workTimeHours is
// task.WorkTimeHours, and timeUntilDeadlineHours is
// task.Deadline.Sub(now).Hours().
func (r *Router) GateScore(task model.Task, now time.Time) float64 {
	workTimeHours, hoursUntilDeadline := taskTimeMetrics(task, now)

	return r.Weights.ImportanceWeight*float64(task.Priority) +
		r.Weights.TimeOfWorkWeight*workTimeHours -
		r.Weights.DeadlineWeight*hoursUntilDeadline
}

// WorkPriorityScore evaluates the work list priority formula:
//
//	(importance^ImportanceExponent) * ((workTimeHours / (max(timeUntilDeadlineHours, 0) + DeadlineBuffer))^PressureComponent)
func (r *Router) WorkPriorityScore(task model.Task, now time.Time) float64 {
	workTimeHours, hoursUntilDeadline := taskTimeMetrics(task, now)
	denom := math.Max(hoursUntilDeadline, 0) + r.PriorityWeights.DeadlineBuffer
	if denom <= 0 || workTimeHours <= 0 {
		return 0
	}

	importanceTerm := math.Pow(float64(task.Priority), r.PriorityWeights.ImportanceExponent)
	pressureTerm := math.Pow(workTimeHours/denom, r.PriorityWeights.PressureComponent)
	return importanceTerm * pressureTerm
}

// SlackPriorityScore evaluates the slack list priority formula:
//
//	EnjoymentWeight*enjoyment + ImportanceWeight*importance + SlackDeadlineWeight*clamp(1 - (timeUntilDeadlineHours / DeadlineCap), 0, 1)
func (r *Router) SlackPriorityScore(task model.Task, now time.Time) float64 {
	_, hoursUntilDeadline := taskTimeMetrics(task, now)

	deadlineTerm := 0.0
	if r.PriorityWeights.DeadlineCap > 0 {
		deadlineTerm = clamp(1.0-(hoursUntilDeadline/r.PriorityWeights.DeadlineCap), 0.0, 1.0)
	}

	return r.PriorityWeights.EnjoymentWeight*float64(task.Enjoyment) +
		r.Weights.ImportanceWeight*float64(task.Priority) +
		r.PriorityWeights.SlackDeadlineWeight*deadlineTerm
}

// Classify evaluates the gate for task at time now and returns the destination
// list (ListWork when gate > ThreshWork, otherwise ListSlack) and gate score.
func (r *Router) Classify(task model.Task, now time.Time) (ListKind, float64) {
	gate := r.GateScore(task, now)
	if gate > r.Weights.ThreshWork {
		return ListWork, gate
	}
	return ListSlack, gate
}

// Route splits a user's unfinished tasks into sorted work and slack lists.
// Finished tasks are omitted from both active lists.
func (r *Router) Route(userID int64, tasks []model.Task) TaskLists {
	now := r.currentTime()

	workList := make([]ScoredTask, 0)
	slackList := make([]ScoredTask, 0)

	for _, task := range tasks {
		if task.Finished {
			continue
		}
		listKind, gate := r.Classify(task, now)
		if listKind == ListWork {
			score := r.WorkPriorityScore(task, now)
			if r.WorkPriority != nil {
				score = r.WorkPriority(task, gate, now)
			}
			workList = append(workList, ScoredTask{
				Task:          task,
				List:          ListWork,
				Gate:          gate,
				PriorityScore: score,
			})
		} else {
			score := r.SlackPriorityScore(task, now)
			if r.SlackPriority != nil {
				score = r.SlackPriority(task, gate, now)
			}
			slackList = append(slackList, ScoredTask{
				Task:          task,
				List:          ListSlack,
				Gate:          gate,
				PriorityScore: score,
			})
		}
	}

	sortScoredTasks(workList)
	sortScoredTasks(slackList)

	return TaskLists{
		UserID:    userID,
		WorkList:  workList,
		SlackList: slackList,
		UpdatedAt: now,
	}
}

func (r *Router) currentTime() time.Time {
	if r.Now != nil {
		return r.Now().UTC()
	}
	return time.Now().UTC()
}

func sortScoredTasks(items []ScoredTask) {
	sort.Slice(items, func(i, j int) bool {
		if items[i].PriorityScore != items[j].PriorityScore {
			return items[i].PriorityScore > items[j].PriorityScore
		}
		if items[i].Gate != items[j].Gate {
			return items[i].Gate > items[j].Gate
		}
		if !items[i].Task.Deadline.Equal(items[j].Task.Deadline) {
			return items[i].Task.Deadline.Before(items[j].Task.Deadline)
		}
		return items[i].Task.ID < items[j].Task.ID
	})
}
