package httpapi

import (
	"encoding/json"
	"net/http"
	"time"

	"github.com/tsumawari/kumo/backend/internal/tasklist"
	"github.com/tsumawari/kumo/backend/internal/ws"
)

// wsUserTopTasks handles GET /ws/users/{userID}/top-tasks
func (a *api) wsUserTopTasks(w http.ResponseWriter, r *http.Request) {
	userID, ok := parsePathID(w, r, "userID")
	if !ok {
		return
	}
	a.serveTopTasksWS(w, r, userID)
}

// wsDefaultTopTasks handles GET /ws/top-tasks (automatically uses the first
// user if one exists, or subscribes to wildcard updates until one is created).
func (a *api) wsDefaultTopTasks(w http.ResponseWriter, r *http.Request) {
	var userID int64
	if users, err := a.store.ListUsers(r.Context()); err == nil && len(users) > 0 {
		userID = users[0].ID
	}
	a.serveTopTasksWS(w, r, userID)
}

func (a *api) serveTopTasksWS(w http.ResponseWriter, r *http.Request, userID int64) {
	conn, err := ws.Upgrade(w, r)
	if err != nil {
		return
	}
	defer conn.Close()

	a.hub.Subscribe(userID, conn)
	defer a.hub.Unsubscribe(userID, conn)

	// Send immediate snapshot on connect so Waybar / mobile gets live state right away.
	var initial tasklist.TopTasksPayload
	if userID > 0 {
		if lists, err := a.lists.Get(r.Context(), userID); err == nil {
			initial = tasklist.TopTasks(lists, tasklist.TopTasksLimit)
		} else {
			initial = tasklist.TopTasksPayload{
				UserID:    userID,
				Tasks:     []tasklist.ScoredTask{},
				UpdatedAt: time.Now().UTC(),
			}
		}
	} else {
		initial = tasklist.TopTasksPayload{
			UserID:    0,
			Tasks:     []tasklist.ScoredTask{},
			UpdatedAt: time.Now().UTC(),
		}
	}
	if data, err := json.Marshal(initial); err == nil {
		if err := conn.WriteText(data); err != nil {
			return
		}
	}

	// Keepalive ping loop so idle connections detect dropped peers cleanly.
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
