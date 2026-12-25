package httpapi

import (
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strconv"
	"time"

	"github.com/tsumawari/kumo/backend/internal/model"
	"github.com/tsumawari/kumo/backend/internal/store"
)

func writeJSON(w http.ResponseWriter, status int, payload any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(payload)
}

func writeError(w http.ResponseWriter, err error) {
	var valErr *model.ValidationError
	switch {
	case errors.As(err, &valErr):
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": valErr.Error()})
	case errors.Is(err, store.ErrNotFound):
		writeJSON(w, http.StatusNotFound, map[string]string{"error": err.Error()})
	case errors.Is(err, store.ErrConflict):
		writeJSON(w, http.StatusConflict, map[string]string{"error": err.Error()})
	default:
		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal server error"})
	}
}

func decodeJSON(w http.ResponseWriter, r *http.Request, dst any) bool {
	defer r.Body.Close()
	dec := json.NewDecoder(io.LimitReader(r.Body, 1<<20))
	dec.DisallowUnknownFields()
	if err := dec.Decode(dst); err != nil {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "invalid JSON body: " + err.Error()})
		return false
	}
	return true
}

func parsePathID(w http.ResponseWriter, r *http.Request, name string) (int64, bool) {
	raw := r.PathValue(name)
	id, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || id <= 0 {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "invalid " + name})
		return 0, false
	}
	return id, true
}

// parseOptionalTimeRange parses ?from=<RFC3339>&to=<RFC3339>.
// Returns (from, to, hasRange, ok). If neither param is provided, hasRange is false.
func parseOptionalTimeRange(w http.ResponseWriter, r *http.Request) (time.Time, time.Time, bool, bool) {
	q := r.URL.Query()
	rawFrom := q.Get("from")
	rawTo := q.Get("to")
	if rawFrom == "" && rawTo == "" {
		return time.Time{}, time.Time{}, false, true
	}
	if rawFrom == "" || rawTo == "" {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "both from and to query parameters are required together"})
		return time.Time{}, time.Time{}, false, false
	}
	from, err := time.Parse(time.RFC3339, rawFrom)
	if err != nil {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "invalid from timestamp (expected RFC3339)"})
		return time.Time{}, time.Time{}, false, false
	}
	to, err := time.Parse(time.RFC3339, rawTo)
	if err != nil {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "invalid to timestamp (expected RFC3339)"})
		return time.Time{}, time.Time{}, false, false
	}
	if to.Before(from) {
		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "to timestamp must not be before from"})
		return time.Time{}, time.Time{}, false, false
	}
	return from, to, true, true
}
