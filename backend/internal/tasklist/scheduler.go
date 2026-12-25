package tasklist

import (
	"context"
	"log"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
)

// StartHourlyRecalculation runs a background goroutine that refreshes every
// user's work_list and slack_list at the top of each clock hour (:00) so
// time-dependent gate and priority scores stay accurate and live subscribers
// receive updated top-3 pushes.
func StartHourlyRecalculation(
	ctx context.Context,
	listUsers func(context.Context) ([]model.User, error),
	mgr *Manager,
	onRefresh func(TaskLists),
) {
	go func() {
		for {
			now := time.Now()
			nextHour := now.Truncate(time.Hour).Add(time.Hour)
			wait := time.Until(nextHour)
			if wait <= 0 {
				wait = time.Hour
			}

			timer := time.NewTimer(wait)
			select {
			case <-ctx.Done():
				timer.Stop()
				return
			case <-timer.C:
			}

			RecalculateAllUsers(ctx, listUsers, mgr, onRefresh)
		}
	}()
}

// RecalculateAllUsers refreshes task lists for every persisted user and invokes
// onRefresh for each refreshed snapshot.
func RecalculateAllUsers(
	ctx context.Context,
	listUsers func(context.Context) ([]model.User, error),
	mgr *Manager,
	onRefresh func(TaskLists),
) {
	users, err := listUsers(ctx)
	if err != nil {
		log.Printf("hourly recalculation: list users failed: %v", err)
		return
	}
	for _, u := range users {
		lists, err := mgr.Refresh(ctx, u.ID)
		if err != nil {
			log.Printf("hourly recalculation: refresh user %d failed: %v", u.ID, err)
			continue
		}
		if onRefresh != nil {
			onRefresh(lists)
		}
	}
}
