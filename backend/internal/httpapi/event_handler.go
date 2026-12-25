package httpapi

import (
	"context"
	"net/http"

	"github.com/tsumawari/kumo/backend/internal/model"
)

func (a *api) broadcastEvents(ctx context.Context, userID int64) {
	if a.hub == nil {
		return
	}
	events, err := a.store.GetUserEvents(ctx, userID)
	if err != nil {
		return
	}
	a.hub.BroadcastEvents(userID, events)
}

func (a *api) getUserEvents(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	from, to, hasRange, ok := parseOptionalTimeRange(w, r)
	if !ok {
		return
	}
	var (
		events []model.CalendarEvent
		err    error
	)
	if hasRange {
		events, err = a.store.GetUserEventsInRange(r.Context(), userID, from, to)
	} else {
		events, err = a.store.GetUserEvents(r.Context(), userID)
	}
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, events)
}

func (a *api) getEvent(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	eventID, ok := parsePathID(w, r, "eventID")
	if !ok {
		return
	}
	event, err := a.store.GetEvent(r.Context(), userID, eventID)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, event)
}

func (a *api) addEvent(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	var in model.CreateEventInput
	if !decodeJSON(w, r, &in) {
		return
	}
	event, err := a.store.AddEvent(r.Context(), userID, in)
	if err != nil {
		writeError(w, err)
		return
	}
	a.broadcastEvents(r.Context(), userID)
	writeJSON(w, http.StatusCreated, event)
}

func (a *api) updateEvent(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	eventID, ok := parsePathID(w, r, "eventID")
	if !ok {
		return
	}
	var patch model.UpdateEventInput
	if !decodeJSON(w, r, &patch) {
		return
	}
	event, err := a.store.UpdateEvent(r.Context(), userID, eventID, patch)
	if err != nil {
		writeError(w, err)
		return
	}
	a.broadcastEvents(r.Context(), userID)
	writeJSON(w, http.StatusOK, event)
}

func (a *api) deleteEvent(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	eventID, ok := parsePathID(w, r, "eventID")
	if !ok {
		return
	}
	if err := a.store.DeleteEvent(r.Context(), userID, eventID); err != nil {
		writeError(w, err)
		return
	}
	a.broadcastEvents(r.Context(), userID)
	w.WriteHeader(http.StatusNoContent)
}
