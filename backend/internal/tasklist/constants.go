package tasklist

import "github.com/tsumawari/kumo/backend/internal/model"

// Gate routing and list-priority constants.
//
// All durations (work time, time until deadline, deadline buffer, deadline cap)
// are measured in hours so weights stay on a comparable scale with the 1-10
// importance (priority) and enjoyment ratings.
//
// Gate formula:
//
//	gate = ImportanceWeight*importance + TimeOfWorkWeight*workTimeHours - DeadlineWeight*timeUntilDeadlineHours
//
// Tasks with gate >  ThreshWork are routed to the work list.
// Tasks with gate <= ThreshWork are routed to the slack list.
//
// Work list priority formula:
//
//	(importance^ImportanceExponent) * ((workTimeHours / (max(timeUntilDeadlineHours, 0) + DeadlineBuffer))^PressureComponent)
//
// Slack list priority formula:
//
//	EnjoymentWeight*enjoyment + ImportanceWeight*importance + SlackDeadlineWeight*clamp(1 - (timeUntilDeadlineHours / DeadlineCap), 0, 1)
const (
	// Gate routing weights & threshold
	ImportanceWeight float64 = 1.0
	TimeOfWorkWeight float64 = 1.0
	DeadlineWeight   float64 = 0.25
	ThreshWork       float64 = 0.0

	// Work list priority parameters
	ImportanceExponent float64 = 1.5
	PressureComponent  float64 = 1.2
	DeadlineBuffer     float64 = 1.0 // hours (> 0)

	// Slack list priority parameters (reuses ImportanceWeight above)
	EnjoymentWeight     float64 = 1.2
	SlackDeadlineWeight float64 = 3.0
	DeadlineCap         float64 = 168.0 // hours (7 days, > 0)
)

// GateWeights holds the weights used by the gate router (and shared
// ImportanceWeight used by the slack list). Initialized from package constants
// via DefaultGateWeights(), and structured as a value type so per-user
// customizable weights can be added later.
type GateWeights struct {
	ImportanceWeight float64 `json:"importance_weight"`
	TimeOfWorkWeight float64 `json:"time_of_work_weight"`
	DeadlineWeight   float64 `json:"deadline_weight"`
	ThreshWork       float64 `json:"thresh_work"`
}

// DefaultGateWeights returns the gate weights configured by the package constants.
func DefaultGateWeights() GateWeights {
	return GateWeights{
		ImportanceWeight: ImportanceWeight,
		TimeOfWorkWeight: TimeOfWorkWeight,
		DeadlineWeight:   DeadlineWeight,
		ThreshWork:       ThreshWork,
	}
}

// PriorityWeights holds the parameters used by the work list and slack list
// priority formulas. Initialized from package constants via DefaultPriorityWeights().
type PriorityWeights struct {
	ImportanceExponent  float64 `json:"importance_exponent"`
	PressureComponent   float64 `json:"pressure_component"`
	DeadlineBuffer      float64 `json:"deadline_buffer"`
	EnjoymentWeight     float64 `json:"enjoyment_weight"`
	SlackDeadlineWeight float64 `json:"slack_deadline_weight"`
	DeadlineCap         float64 `json:"deadline_cap"`
}

// DefaultPriorityWeights returns the priority weights configured by the package constants.
func DefaultPriorityWeights() PriorityWeights {
	return PriorityWeights{
		ImportanceExponent:  ImportanceExponent,
		PressureComponent:   PressureComponent,
		DeadlineBuffer:      DeadlineBuffer,
		EnjoymentWeight:     EnjoymentWeight,
		SlackDeadlineWeight: SlackDeadlineWeight,
		DeadlineCap:         DeadlineCap,
	}
}

// DefaultUserWeights builds a complete model.UserWeights from package constants.
func DefaultUserWeights(userID int64) model.UserWeights {
	return model.UserWeights{
		UserID:              userID,
		ImportanceWeight:    ImportanceWeight,
		TimeOfWorkWeight:    TimeOfWorkWeight,
		DeadlineWeight:      DeadlineWeight,
		ThreshWork:          ThreshWork,
		ImportanceExponent:  ImportanceExponent,
		PressureComponent:   PressureComponent,
		DeadlineBuffer:      DeadlineBuffer,
		EnjoymentWeight:     EnjoymentWeight,
		SlackDeadlineWeight: SlackDeadlineWeight,
		DeadlineCap:         DeadlineCap,
	}
}

// SplitUserWeights converts a persisted model.UserWeights into GateWeights and PriorityWeights.
func SplitUserWeights(w model.UserWeights) (GateWeights, PriorityWeights) {
	return GateWeights{
			ImportanceWeight: w.ImportanceWeight,
			TimeOfWorkWeight: w.TimeOfWorkWeight,
			DeadlineWeight:   w.DeadlineWeight,
			ThreshWork:       w.ThreshWork,
		}, PriorityWeights{
			ImportanceExponent:  w.ImportanceExponent,
			PressureComponent:   w.PressureComponent,
			DeadlineBuffer:      w.DeadlineBuffer,
			EnjoymentWeight:     w.EnjoymentWeight,
			SlackDeadlineWeight: w.SlackDeadlineWeight,
			DeadlineCap:         w.DeadlineCap,
		}
}
