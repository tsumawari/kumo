package httpapi

import (
	"net/http"

	"github.com/tsumawari/kumo/backend/internal/model"
)

func (a *api) getUserTasks(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	from, to, hasRange, ok := parseOptionalTimeRange(w, r)
	if !ok {
		return
	}
	var (
		tasks []model.Task
		err   error
	)
	if hasRange {
		tasks, err = a.store.GetUserTasksInRange(r.Context(), userID, from, to)
	} else {
		tasks, err = a.store.GetUserTasks(r.Context(), userID)
	}
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, tasks)
}

func (a *api) getTask(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	taskID, ok := parsePathID(w, r, "taskID")
	if !ok {
		return
	}
	task, err := a.store.GetTask(r.Context(), userID, taskID)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, task)
}

func (a *api) addTask(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	var in model.CreateTaskInput
	if !decodeJSON(w, r, &in) {
		return
	}
	task, err := a.store.AddTask(r.Context(), userID, in)
	if err != nil {
		writeError(w, err)
		return
	}
	a.syncTaskLists(r.Context(), userID)
	writeJSON(w, http.StatusCreated, task)
}

func (a *api) updateTask(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	taskID, ok := parsePathID(w, r, "taskID")
	if !ok {
		return
	}
	var patch model.UpdateTaskInput
	if !decodeJSON(w, r, &patch) {
		return
	}
	task, err := a.store.UpdateTask(r.Context(), userID, taskID, patch)
	if err != nil {
		writeError(w, err)
		return
	}
	a.syncTaskLists(r.Context(), userID)
	writeJSON(w, http.StatusOK, task)
}

func (a *api) deleteTask(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	taskID, ok := parsePathID(w, r, "taskID")
	if !ok {
		return
	}
	if err := a.store.DeleteTask(r.Context(), userID, taskID); err != nil {
		writeError(w, err)
		return
	}
	a.syncTaskLists(r.Context(), userID)
	w.WriteHeader(http.StatusNoContent)
}
