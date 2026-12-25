package ws

import (
	"encoding/json"
	"sync"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/tasklist"
)

// Topic names for multiplexed per-user WebSocket streams.
const (
	TopicTopTasks = "top-tasks"
	TopicEvents   = "events"
)

// EventsPayload is the live calendar-events snapshot pushed over `/ws/events`
// and `/ws/users/{userID}/events` on connect and on every event mutation.
type EventsPayload struct {
	UserID    int64                 `json:"user_id"`
	Events    []model.CalendarEvent `json:"events"`
	UpdatedAt time.Time             `json:"updated_at"`
}

type subKey struct {
	topic  string
	userID int64
}

// Hub manages active WebSocket subscribers per (topic, userID) and broadcasts
// live JSON frames whenever tasks or calendar events change.
//
// Subscribers registered under userID == 0 ("default/wildcard") receive updates
// for whichever user is active (useful for single-user desktop clients before
// the first user is created).
type Hub struct {
	mu          sync.RWMutex
	subscribers map[subKey]map[*Conn]struct{}
}

func NewHub() *Hub {
	return &Hub{
		subscribers: make(map[subKey]map[*Conn]struct{}),
	}
}

func (h *Hub) Subscribe(topic string, userID int64, conn *Conn) {
	key := subKey{topic: topic, userID: userID}
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.subscribers[key] == nil {
		h.subscribers[key] = make(map[*Conn]struct{})
	}
	h.subscribers[key][conn] = struct{}{}
}

func (h *Hub) Unsubscribe(topic string, userID int64, conn *Conn) {
	key := subKey{topic: topic, userID: userID}
	h.mu.Lock()
	defer h.mu.Unlock()
	if conns, ok := h.subscribers[key]; ok {
		delete(conns, conn)
		if len(conns) == 0 {
			delete(h.subscribers, key)
		}
	}
}

// BroadcastTopTasks computes the top 3 tasks from lists and pushes JSON to all
// TopicTopTasks subscribers for lists.UserID (plus any wildcard userID=0 listeners).
func (h *Hub) BroadcastTopTasks(lists tasklist.TaskLists) {
	payload := tasklist.TopTasks(lists, tasklist.TopTasksLimit)
	data, err := json.Marshal(payload)
	if err != nil {
		return
	}
	h.broadcastRaw(TopicTopTasks, lists.UserID, data)
}

// BroadcastEvents pushes the user's current calendar events to all TopicEvents
// subscribers for userID (plus any wildcard userID=0 listeners).
func (h *Hub) BroadcastEvents(userID int64, events []model.CalendarEvent) {
	if events == nil {
		events = make([]model.CalendarEvent, 0)
	}
	payload := EventsPayload{
		UserID:    userID,
		Events:    events,
		UpdatedAt: time.Now().UTC(),
	}
	data, err := json.Marshal(payload)
	if err != nil {
		return
	}
	h.broadcastRaw(TopicEvents, userID, data)
}

func (h *Hub) broadcastRaw(topic string, userID int64, data []byte) {
	h.mu.RLock()
	targets := make([]*Conn, 0)
	for conn := range h.subscribers[subKey{topic: topic, userID: userID}] {
		targets = append(targets, conn)
	}
	if userID != 0 {
		for conn := range h.subscribers[subKey{topic: topic, userID: 0}] {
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
