package httpapi

import (
	"context"
	"net/http"

	"github.com/tsumawari/kumo/backend/internal/tasklist"
)

func (a *api) syncTaskLists(ctx context.Context, userID int64) {
	lists, err := a.lists.Refresh(ctx, userID)
	if err != nil {
		a.lists.Invalidate(userID)
		return
	}
	if a.hub != nil {
		a.hub.BroadcastTopTasks(lists)
	}
}

func (a *api) loadTaskLists(w http.ResponseWriter, r *http.Request) (tasklist.TaskLists, bool) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return tasklist.TaskLists{}, false
	}

	var (
		lists tasklist.TaskLists
		err   error
	)
	if r.URL.Query().Get("refresh") == "true" {
		lists, err = a.lists.Refresh(r.Context(), userID)
	} else {
		lists, err = a.lists.Get(r.Context(), userID)
	}
	if err != nil {
		writeError(w, err)
		return tasklist.TaskLists{}, false
	}
	return lists, true
}

func (a *api) getTaskLists(w http.ResponseWriter, r *http.Request) {
	lists, ok := a.loadTaskLists(w, r)
	if !ok {
		return
	}
	writeJSON(w, http.StatusOK, lists)
}

func (a *api) getWorkList(w http.ResponseWriter, r *http.Request) {
	lists, ok := a.loadTaskLists(w, r)
	if !ok {
		return
	}
	writeJSON(w, http.StatusOK, lists.WorkList)
}

func (a *api) getSlackList(w http.ResponseWriter, r *http.Request) {
	lists, ok := a.loadTaskLists(w, r)
	if !ok {
		return
	}
	writeJSON(w, http.StatusOK, lists.SlackList)
}

func (a *api) getTopTasks(w http.ResponseWriter, r *http.Request) {
	lists, ok := a.loadTaskLists(w, r)
	if !ok {
		return
	}
	writeJSON(w, http.StatusOK, tasklist.TopTasks(lists, tasklist.TopTasksLimit))
}
