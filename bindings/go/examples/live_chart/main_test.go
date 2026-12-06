package main

import (
	"context"
	"encoding/json"
	"strings"
	"testing"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
)

func TestTheProducerGoroutineFeedsTheChart(t *testing.T) {
	app, err := tui.Open(tui.WithHeadless(), tui.WithSize(48, 12))
	if err != nil {
		t.Fatal(err)
	}
	defer app.Close()
	if err := app.Mount(View()); err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	done := make(chan error, 1)
	go func() { done <- app.Run(ctx) }()
	const count = 30
	go produce(ctx, app, time.Millisecond, count)
	received := 0
	for event := range app.Events() {
		if err := Handle(app, event, &received); err != nil {
			t.Fatal(err)
		}
		if received == count {
			cancel()
		}
	}
	if err := <-done; err != context.Canceled {
		t.Fatalf("Run: %v", err)
	}
	key, _ := app.Key("load")
	reply, err := app.Call("widget_state", map[string]any{"key": key})
	if err != nil {
		t.Fatal(err)
	}
	var state struct {
		Datasets []struct {
			Points int        `json:"points"`
			Newest [2]float64 `json:"newest"`
		} `json:"datasets"`
	}
	if err := json.Unmarshal(reply, &state); err != nil {
		t.Fatal(err)
	}
	if len(state.Datasets) != 1 || state.Datasets[0].Points != count || state.Datasets[0].Newest[0] != 14.5 {
		t.Fatalf("chart state %s", reply)
	}
	screen := tuitest.ScreenText(mustSnapshot(t, app))
	if !strings.Contains(screen, "30 samples, last") || !strings.Contains(screen, "now") {
		t.Fatalf("screen\n%s", screen)
	}
}

func mustSnapshot(t *testing.T, app *tui.App) string {
	t.Helper()
	text, err := app.SnapshotText()
	if err != nil {
		t.Fatal(err)
	}
	return text
}

func TestTheHeadlessDemoRuns(t *testing.T) {
	if err := run(context.Background(), true); err != nil {
		t.Fatal(err)
	}
}
