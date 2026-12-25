package ws

import (
	"encoding/json"
	"sync"

	"github.com/tsumawari/kumo/backend/internal/tasklist"
)

// Hub manages active WebSocket subscribers and broadcasts TopTasksPayload JSON
// frames whenever a user's task lists change or recalculate on the hour.
//
// Subscribers registered under userID == 0 ("default/wildcard") receive updates
// for whichever user is active (useful for local single-user Waybar before the
// first user is created).
type Hub struct {
	mu          sync.RWMutex
	subscribers map[int64]map[*Conn]struct{}
}

func NewHub() *Hub {
	return &Hub{
		subscribers: make(map[int64]map[*Conn]struct{}),
	}
}

func (h *Hub) Subscribe(userID int64, conn *Conn) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.subscribers[userID] == nil {
		h.subscribers[userID] = make(map[*Conn]struct{})
	}
	h.subscribers[userID][conn] = struct{}{}
}

func (h *Hub) Unsubscribe(userID int64, conn *Conn) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if conns, ok := h.subscribers[userID]; ok {
		delete(conns, conn)
		if len(conns) == 0 {
			delete(h.subscribers, userID)
		}
	}
}

// BroadcastTopTasks computes the top 3 tasks from lists and pushes JSON to all
// subscribers for lists.UserID (plus any wildcard userID=0 listeners).
func (h *Hub) BroadcastTopTasks(lists tasklist.TaskLists) {
	payload := tasklist.TopTasks(lists, tasklist.TopTasksLimit)
	data, err := json.Marshal(payload)
	if err != nil {
		return
	}
	h.broadcastRaw(lists.UserID, data)
}

func (h *Hub) broadcastRaw(userID int64, data []byte) {
	h.mu.RLock()
	targets := make([]*Conn, 0)
	for conn := range h.subscribers[userID] {
		targets = append(targets, conn)
	}
	if userID != 0 {
		for conn := range h.subscribers[0] {
			targets = append(targets, conn)
		}
	}
	h.mu.RUnlock()

	for _, conn := range targets {
		if err := conn.WriteText(data); err != nil {
			_ = conn.Close()
		}
	}
}
