package httpapi

import (
	"encoding/json"
	"net/http"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/tasklist"
	"github.com/tsumawari/kumo/backend/internal/ws"
)

func (a *api) defaultWSUserID(r *http.Request) int64 {
	if users, err := a.store.ListUsers(r.Context()); err == nil && len(users) > 0 {
		return users[0].ID
	}
	return 0
}

// wsUserTopTasks handles GET /ws/users/{userID}/top-tasks
func (a *api) wsUserTopTasks(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	a.serveTopTasksWS(w, r, userID)
}

// wsDefaultTopTasks handles GET /ws/top-tasks
func (a *api) wsDefaultTopTasks(w http.ResponseWriter, r *http.Request) {
	a.serveTopTasksWS(w, r, a.defaultWSUserID(r))
}

// wsUserEvents handles GET /ws/users/{userID}/events
func (a *api) wsUserEvents(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	a.serveEventsWS(w, r, userID)
}

// wsDefaultEvents handles GET /ws/events
func (a *api) wsDefaultEvents(w http.ResponseWriter, r *http.Request) {
	a.serveEventsWS(w, r, a.defaultWSUserID(r))
}

func (a *api) serveTopTasksWS(w http.ResponseWriter, r *http.Request, userID int64) {
	initial := tasklist.TopTasksPayload{
		UserID:    userID,
		Tasks:     []tasklist.ScoredTask{},
		UpdatedAt: time.Now().UTC(),
	}
	if userID > 0 {
		if lists, err := a.lists.Get(r.Context(), userID); err == nil {
			initial = tasklist.TopTasks(lists, tasklist.TopTasksLimit)
		}
	}
	a.serveTopicWS(w, r, ws.TopicTopTasks, userID, initial)
}

func (a *api) serveEventsWS(w http.ResponseWriter, r *http.Request, userID int64) {
	events := make([]model.CalendarEvent, 0)
	if userID > 0 {
		if fetched, err := a.store.GetUserEvents(r.Context(), userID); err == nil {
			events = fetched
		}
	}
	initial := ws.EventsPayload{
		UserID:    userID,
		Events:    events,
		UpdatedAt: time.Now().UTC(),
	}
	a.serveTopicWS(w, r, ws.TopicEvents, userID, initial)
}

// serveTopicWS handles the shared WebSocket lifecycle: upgrade, subscribe,
// immediate initial JSON snapshot, periodic keepalive pings, and clean drain.
func (a *api) serveTopicWS(w http.ResponseWriter, r *http.Request, topic string, userID int64, initial any) {
	conn, err := ws.Upgrade(w, r)
	if err != nil {
		return
	}
	defer conn.Close()

	a.hub.Subscribe(topic, userID, conn)
	defer a.hub.Unsubscribe(topic, userID, conn)

	if data, err := json.Marshal(initial); err == nil {
		if err := conn.WriteText(data); err != nil {
			return
		}
	}

	done := make(chan struct{})
	go func() {
		ticker := time.NewTicker(30 * time.Second)
		defer ticker.Stop()
		for {
			select {
			case <-done:
				return
			case <-ticker.C:
				if err := conn.WritePing(); err != nil {
					_ = conn.Close()
					return
				}
			}
		}
	}()

	conn.DrainUntilClose()
	close(done)
}
