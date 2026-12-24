package httpapi

import (
	"net/http"

	"github.com/tsumawari/kumo/backend/internal/model"
)

func (a *api) createUser(w http.ResponseWriter, r *http.Request) {
	var in model.CreateUserInput
	if !decodeJSON(w, r, &in) {
		return
	}
	user, err := a.store.CreateUser(r.Context(), in)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, user)
}

func (a *api) listUsers(w http.ResponseWriter, r *http.Request) {
	users, err := a.store.ListUsers(r.Context())
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, users)
}

func (a *api) getUser(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	user, err := a.store.GetUser(r.Context(), userID)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, user)
}

func (a *api) deleteUser(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	if err := a.store.DeleteUser(r.Context(), userID); err != nil {
		writeError(w, err)
		return
	}
	a.lists.Invalidate(userID)
	w.WriteHeader(http.StatusNoContent)
}
