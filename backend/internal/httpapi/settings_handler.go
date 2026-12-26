package httpapi

import (
	"errors"
	"net/http"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/store"
	"github.com/tsumawari/kumo/backend/internal/tasklist"
)

func defaultSettingsFor(userID int64) model.UserSettings {
	return model.DefaultUserSettings(userID, tasklist.DefaultUserWeights(userID))
}

func (a *api) getUserSettings(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	if _, err := a.store.GetUser(r.Context(), userID); err != nil {
		writeError(w, err)
		return
	}
	settings, err := a.store.GetUserSettings(r.Context(), userID)
	if errors.Is(err, store.ErrNotFound) {
		writeJSON(w, http.StatusOK, defaultSettingsFor(userID))
		return
	}
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, settings)
}

func (a *api) updateUserSettings(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	var in model.UserSettings
	if !decodeJSON(w, r, &in) {
		return
	}
	saved, err := a.store.UpsertUserSettings(r.Context(), userID, in)
	if err != nil {
		writeError(w, err)
		return
	}
	a.syncTaskLists(r.Context(), userID)
	writeJSON(w, http.StatusOK, saved)
}

func (a *api) patchUserSettings(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	var patch model.UpdateSettingsInput
	if !decodeJSON(w, r, &patch) {
		return
	}
	saved, err := a.store.PatchUserSettings(r.Context(), userID, defaultSettingsFor(userID), patch)
	if err != nil {
		writeError(w, err)
		return
	}
	// Recalculate task lists in case any weight field was patched.
	a.syncTaskLists(r.Context(), userID)
	writeJSON(w, http.StatusOK, saved)
}

func (a *api) resetUserSettings(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	if err := a.store.ResetUserSettings(r.Context(), userID); err != nil {
		writeError(w, err)
		return
	}
	a.syncTaskLists(r.Context(), userID)
	writeJSON(w, http.StatusOK, defaultSettingsFor(userID))
}
