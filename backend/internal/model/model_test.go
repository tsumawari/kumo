package model

import (
	"testing"
	"time"
)

func TestTaskCreationAndUpdates(t *testing.T) {
	deadline := time.Date(2026, 12, 24, 18, 0, 0, 0, time.UTC)

	task, err := (CreateTaskInput{
		Title:           "Finish backend schema",
		Category:        "Work",
		Deadline:        deadline,
		Enjoyment:     7,
		Priority:      9,
		WorkTimeHours: 1.5,
	}).ToTask(42)
	if err != nil {
		t.Fatalf("expected valid task, got error: %v", err)
	}
	if task.Finished {
		t.Fatalf("expected new task finished=false, got true")
	}
	if task.UserID != 42 || task.Category != "Work" {
		t.Fatalf("unexpected task fields: %+v", task)
	}

	// Edit every attribute via UpdateTaskInput
	newTitle := "Ship backend"
	newCat := "Engineering"
	newDeadline := deadline.Add(24 * time.Hour)
	newEnjoyment := 10
	newPriority := 8
	newWork := 2.0
	finished := true

	err = (UpdateTaskInput{
		Title:         &newTitle,
		Category:      &newCat,
		Deadline:      &newDeadline,
		Enjoyment:     &newEnjoyment,
		Priority:      &newPriority,
		WorkTimeHours: &newWork,
		Finished:      &finished,
	}).Apply(&task)
	if err != nil {
		t.Fatalf("expected valid patch, got: %v", err)
	}
	if task.Title != newTitle || task.Category != newCat || !task.Deadline.Equal(newDeadline) ||
		task.Enjoyment != 10 || task.Priority != 8 || task.WorkTimeHours != 2.0 || !task.Finished {
		t.Fatalf("patch not applied cleanly: %+v", task)
	}

	// Bounds checks
	badEnjoyment := 11
	if err := (UpdateTaskInput{Enjoyment: &badEnjoyment}).Apply(&task); err == nil {
		t.Fatalf("expected error for enjoyment=11")
	}
	badPriority := 0
	if err := (UpdateTaskInput{Priority: &badPriority}).Apply(&task); err == nil {
		t.Fatalf("expected error for priority=0")
	}
	badWorkTime := 0.0
	if err := (UpdateTaskInput{WorkTimeHours: &badWorkTime}).Apply(&task); err == nil {
		t.Fatalf("expected error for work_time_hours=0")
	}
}

func TestCalendarEventCreationAndUpdates(t *testing.T) {
	start := time.Date(2026, 12, 24, 14, 0, 0, 0, time.UTC)
	end := start.Add(90 * time.Minute)

	ev, err := (CreateEventInput{
		Title:     "Design review",
		Category:  "Work",
		StartTime: start,
		EndTime:   end,
		Priority:  2,
	}).ToEvent(7)
	if err != nil {
		t.Fatalf("expected valid event, got: %v", err)
	}
	if ev.UserID != 7 || ev.Category != "Work" || ev.Priority != 2 {
		t.Fatalf("unexpected event fields: %+v", ev)
	}

	// Reject priority outside 1..3
	if _, err := (CreateEventInput{
		Title:     "Bad priority",
		StartTime: start,
		EndTime:   end,
		Priority:  4,
	}).ToEvent(7); err == nil {
		t.Fatalf("expected error for priority=4")
	}

	// Reject end before start on update
	earlierEnd := start.Add(-time.Hour)
	if err := (UpdateEventInput{EndTime: &earlierEnd}).Apply(&ev); err == nil {
		t.Fatalf("expected error when end_time < start_time")
	}
}
