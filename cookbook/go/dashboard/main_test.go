package main

import (
	"reflect"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// tick moves the session clock one sample period at a time: a single long
// Advance runs an interval timer once, not once per period that passed.
func tick(pilot *tuitest.AppPilot, samples int) {
	for range samples {
		pilot.Advance(SampleInterval)
	}
}

func TestSamplesFillTheGaugesHistoryAndTable(t *testing.T) {
	dashboard := NewDashboard(NewDemoMetrics(7))
	pilot := tuitest.RunTest(t, dashboard, 90, 24)
	tick(pilot, 3)
	if dashboard.Samples != 4 { // one at mount, one per tick
		t.Fatalf("%d samples", dashboard.Samples)
	}
	if data := ui.MustQueryOne[*ui.Sparkline](dashboard, "#cpu-history").Data(); len(data) != 4 {
		t.Fatalf("cpu history %v", data)
	}
	table := ui.MustQueryOne[*ui.DataTable](dashboard, "#services")
	if rows := table.Rows(); !reflect.DeepEqual(rows, []string{"api", "worker", "postgres", "redis"}) {
		t.Fatalf("rows %v", rows)
	}
	screen := pilot.ScreenText()
	for _, text := range []string{"Service monitor", "CPU", "Memory", "Requests per second", "postgres", "4 samples"} {
		if !strings.Contains(screen, text) {
			t.Fatalf("%q is not on the screen:\n%s", text, screen)
		}
	}
	// The history keeps the latest History samples.
	tick(pilot, History)
	if data := ui.MustQueryOne[*ui.Sparkline](dashboard, "#requests-history").Data(); len(data) != History {
		t.Fatalf("%d requests samples", len(data))
	}
}

func TestPauseStopsSamplingUntilResumed(t *testing.T) {
	dashboard := NewDashboard(NewDemoMetrics(7))
	pilot := tuitest.RunTest(t, dashboard, 90, 24)
	pilot.Press("p")
	if !strings.Contains(pilot.ScreenText(), "paused") {
		t.Fatal("the status does not say paused")
	}
	tick(pilot, 3)
	if dashboard.Samples != 1 {
		t.Fatalf("%d samples while paused", dashboard.Samples)
	}
	pilot.Press("p")
	if dashboard.Samples != 2 {
		t.Fatalf("%d samples: resuming should sample at once", dashboard.Samples)
	}
	tick(pilot, 1)
	if dashboard.Samples != 3 {
		t.Fatalf("%d samples", dashboard.Samples)
	}
}

// scripted replays fixed error rates and one slow service.
type scripted struct{ rates []float64 }

func (s *scripted) Sample() Sample {
	rate := s.rates[0]
	s.rates = s.rates[1:]
	return Sample{CPU: 50, Memory: 25, Requests: 42, ErrorRate: rate,
		Services: []Service{{Name: "api", LatencyMS: 250, Healthy: false}}}
}

func TestAlertsOncePerThresholdCrossing(t *testing.T) {
	dashboard := NewDashboard(&scripted{rates: []float64{1, 7.5, 8, 2, 6}})
	pilot := tuitest.RunTest(t, dashboard, 90, 24)
	tick(pilot, 4)
	if want := []string{"Error rate is 7.5%", "Error rate is 6.0%"}; !reflect.DeepEqual(dashboard.Alerts, want) {
		t.Fatalf("alerts %v", dashboard.Alerts)
	}
	if !strings.Contains(pilot.ScreenText(), "Error rate is 6.0%") {
		t.Fatalf("no notification:\n%s", pilot.ScreenText())
	}
	if progress := ui.MustQueryOne[*ui.ProgressBar](dashboard, "#cpu").Progress(); progress != 50 {
		t.Fatalf("cpu %v", progress)
	}
	if status, _ := ui.MustQueryOne[*ui.DataTable](dashboard, "#services").Cell("api", "Status"); status != "SLOW" {
		t.Fatalf("api status %q", status)
	}
}
