package httpapi

import (
	"errors"
	"net/http"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/store"
	"github.com/tsumawari/kumo/backend/internal/tasklist"
)

func (a *api) getUserWeights(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	if _, err := a.store.GetUser(r.Context(), userID); err != nil {
		writeError(w, err)
		return
	}
	weights, err := a.store.GetUserWeights(r.Context(), userID)
	if errors.Is(err, store.ErrNotFound) {
		writeJSON(w, http.StatusOK, tasklist.DefaultUserWeights(userID))
		return
	}
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, weights)
}

func (a *api) updateUserWeights(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	var in model.UserWeights
	if !decodeJSON(w, r, &in) {
		return
	}
	saved, err := a.store.UpsertUserWeights(r.Context(), userID, in)
	if err != nil {
		writeError(w, err)
		return
	}
	// Immediately recalculate work/slack lists with the new weights & push via WebSocket.
	a.syncTaskLists(r.Context(), userID)
	writeJSON(w, http.StatusOK, saved)
}

func (a *api) resetUserWeights(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	if err := a.store.ResetUserWeights(r.Context(), userID); err != nil {
		writeError(w, err)
		return
	}
	a.syncTaskLists(r.Context(), userID)
	writeJSON(w, http.StatusOK, tasklist.DefaultUserWeights(userID))
}
