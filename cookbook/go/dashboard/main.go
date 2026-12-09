// Command dashboard is a monitoring dashboard: live gauges, history
// sparklines and a service table. It is a starter for the Termite ui package.
//
//	go run .
//
// The numbers come from DemoMetrics, a seeded random walk, so the starter
// runs anywhere. To watch something real, implement Metrics (gopsutil, an
// HTTP health endpoint, a database query) and pass it to NewDashboard. When
// Sample blocks on the network, call it from a worker (App.RunWorker) and
// hand the result to the UI goroutine with Worker.Post or App.Do.
//
// P pauses and resumes sampling, D switches between the dark and light
// themes, and Ctrl+Q or Escape quits. An error rate above AlertErrorRate
// raises a notification once each time it is crossed.
package main

import (
	"context"
	"fmt"
	"math/rand"
	"os"
	"os/signal"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// SampleInterval is the time between samples, on the session clock.
const SampleInterval = time.Second

// History is how many samples the sparklines keep; 20 columns fit three
// cards in an 80-column terminal.
const History = 20

// AlertErrorRate is the error rate (percent) that raises an alert.
const AlertErrorRate = 5.0

// Service is one row of the service table.
type Service struct {
	Name      string
	LatencyMS float64
	Healthy   bool
}

// Sample is one reading of everything the dashboard shows.
type Sample struct {
	CPU, Memory float64 // percent, 0 to 100
	Requests    float64 // requests per second
	ErrorRate   float64 // percent of requests that failed
	Services    []Service
}

// Metrics is anything that can take a sample. Sample runs on the UI
// goroutine, so it must return quickly.
type Metrics interface {
	Sample() Sample
}

// DemoMetrics produces plausible, reproducible numbers: each value wanders
// from the last one.
type DemoMetrics struct {
	random                        *rand.Rand
	cpu, memory, requests, errors float64
	services                      []string
	latency, limit                map[string]float64
}

// NewDemoMetrics returns a random walk seeded with seed.
func NewDemoMetrics(seed int64) *DemoMetrics {
	return &DemoMetrics{
		random: rand.New(rand.NewSource(seed)),
		cpu:    35, memory: 52, requests: 120, errors: 0.8,
		services: []string{"api", "worker", "postgres", "redis"},
		latency:  map[string]float64{"api": 42, "worker": 130, "postgres": 8, "redis": 1.2},
		// A service is unhealthy while its latency is above its limit.
		limit: map[string]float64{"api": 100, "worker": 300, "postgres": 20, "redis": 3},
	}
}

func (d *DemoMetrics) wander(value, step, low, high float64) float64 {
	return min(high, max(low, value+(d.random.Float64()*2-1)*step))
}

// Sample moves every value a little.
func (d *DemoMetrics) Sample() Sample {
	d.cpu = d.wander(d.cpu, 8, 2, 99)
	d.memory = d.wander(d.memory, 2, 20, 95)
	d.requests = d.wander(d.requests, 25, 0, 400)
	d.errors = d.wander(d.errors, 0.6, 0, 9)
	sample := Sample{CPU: d.cpu, Memory: d.memory, Requests: d.requests, ErrorRate: d.errors}
	for _, name := range d.services {
		base := d.latency[name]
		latency := d.wander(base, base*0.2, base*0.3, base*3)
		d.latency[name] = latency
		sample.Services = append(sample.Services, Service{name, latency, latency < d.limit[name]})
	}
	return sample
}

// Dashboard is the app. Its state lives on the UI goroutine, so it needs no locks.
type Dashboard struct {
	ui.App
	Metrics Metrics
	// Samples counts the samples taken; Alerts lists the alerts raised.
	Samples  int
	Alerts   []string
	Paused   bool
	history  map[string][]float64
	alerting bool
	timer    *ui.Timer
}

// NewDashboard returns a dashboard fed by metrics.
func NewDashboard(metrics Metrics) *Dashboard {
	d := &Dashboard{Metrics: metrics, history: map[string][]float64{}}
	d.Title = "Service monitor"
	return d
}

// CSS lays the three cards out in a row above the table.
func (d *Dashboard) CSS() string {
	return `
#cards { height: 7; }
.card { width: 1fr; height: 7; padding: 0 1; border: round $panel; }
.card-title { height: 1; color: $muted; }
#requests-value { color: $accent; }
.spark { height: 1; color: $accent; }
#services { height: 1fr; border: round $panel; }
#status { height: 1; color: $muted; }
`
}

// Bindings pause sampling, switch the theme and quit.
func (d *Dashboard) Bindings() []ui.Binding {
	return []ui.Binding{
		ui.Bind("p", "toggle_pause", "Pause"),
		ui.Bind("d", "toggle_dark", "Theme"),
		ui.Bind("ctrl+q", "quit", "Quit"),
	}
}

// Compose builds the cards, the service table and the status line.
func (d *Dashboard) Compose(c *ui.Composer) {
	spark := func(id string) *ui.Sparkline {
		s := ui.NewSparkline(nil, ui.ID(id), ui.Classes("spark"))
		s.Columns = History
		return s
	}
	gauge := func(id string) *ui.ProgressBar {
		bar := ui.NewProgressBar(100, ui.ID(id))
		bar.ShowETA = false
		return bar
	}
	c.Add(ui.NewHeader())
	c.With(ui.NewHorizontal(ui.ID("cards")), func() {
		c.With(ui.NewVertical(ui.Classes("card")), func() {
			c.Add(ui.NewLabel("CPU", ui.Classes("card-title")), gauge("cpu"), spark("cpu-history"))
		})
		c.With(ui.NewVertical(ui.Classes("card")), func() {
			c.Add(ui.NewLabel("Memory", ui.Classes("card-title")), gauge("memory"), spark("memory-history"))
		})
		c.With(ui.NewVertical(ui.Classes("card")), func() {
			c.Add(ui.NewLabel("Requests per second", ui.Classes("card-title")),
				ui.NewDigits("0", ui.ID("requests-value")), spark("requests-history"))
		})
	})
	table := ui.NewDataTable(ui.ID("services"))
	table.ShowCursor = false
	for _, column := range []struct {
		label string
		width int
	}{{"Service", 12}, {"Latency", 10}, {"Status", 10}} {
		if _, err := table.AddColumnKeyed(column.label, column.label, column.width); err != nil {
			panic(err) // the keys above are distinct
		}
	}
	c.Add(table)
	c.Add(ui.NewLabel("", ui.ID("status")))
	c.Add(ui.NewFooter())
}

// OnMount takes the first sample and starts the timer.
func (d *Dashboard) OnMount() {
	d.refresh()
	d.timer = d.SetInterval(SampleInterval, d.refresh)
}

// refresh takes one sample and updates every widget from it.
func (d *Dashboard) refresh() {
	sample := d.Metrics.Sample()
	d.Samples++

	ui.MustQueryOne[*ui.ProgressBar](d, "#cpu").SetProgress(float64(int(sample.CPU + 0.5)))
	ui.MustQueryOne[*ui.ProgressBar](d, "#memory").SetProgress(float64(int(sample.Memory + 0.5)))
	ui.MustQueryOne[*ui.Digits](d, "#requests-value").Update(fmt.Sprintf("%.0f", sample.Requests))
	for _, reading := range []struct {
		name  string
		value float64
	}{{"cpu", sample.CPU}, {"memory", sample.Memory}, {"requests", sample.Requests}} {
		name := reading.name
		values := append(d.history[name], reading.value)
		if len(values) > History {
			values = values[len(values)-History:]
		}
		d.history[name] = values
		ui.MustQueryOne[*ui.Sparkline](d, "#"+name+"-history").SetData(values)
	}

	d.updateServices(sample.Services)
	d.checkAlert(sample.ErrorRate)
	ui.MustQueryOne[*ui.Label](d, "#status").Update(
		fmt.Sprintf("%d samples, error rate %.1f%%", d.Samples, sample.ErrorRate))
}

// updateServices adds a row per new service and rewrites the cells of known ones.
func (d *Dashboard) updateServices(services []Service) {
	table := ui.MustQueryOne[*ui.DataTable](d, "#services")
	for _, service := range services {
		latency := fmt.Sprintf("%.1f ms", service.LatencyMS)
		status := "ok"
		if !service.Healthy {
			status = "SLOW"
		}
		if _, err := table.Row(service.Name); err == nil {
			_ = table.UpdateCell(service.Name, "Latency", latency) // the row and columns exist
			_ = table.UpdateCell(service.Name, "Status", status)
		} else if _, err := table.AddRowKeyed(service.Name, service.Name, latency, status); err != nil {
			d.Fail(err)
		}
	}
}

// checkAlert notifies when the error rate crosses the threshold, not on every sample.
func (d *Dashboard) checkAlert(errorRate float64) {
	above := errorRate > AlertErrorRate
	if above && !d.alerting {
		message := fmt.Sprintf("Error rate is %.1f%%", errorRate)
		d.Alerts = append(d.Alerts, message)
		d.Notify(message, ui.NotifyTitle("Alert"), ui.Severity("error"))
	}
	d.alerting = above
}

// Actions run the P binding; D and Ctrl+Q use the built-in toggle_dark and quit.
func (d *Dashboard) Actions() ui.Actions {
	return ui.Actions{"toggle_pause": func(...any) {
		d.Paused = !d.Paused
		if d.Paused {
			d.timer.Pause()
			ui.MustQueryOne[*ui.Label](d, "#status").Update(fmt.Sprintf("%d samples, paused (P resumes)", d.Samples))
			return
		}
		// A paused timer keeps its deadline, so it would fire at once on
		// resume as well. Reset it to start a fresh period and sample now.
		d.timer.Resume()
		d.timer.Reset()
		d.refresh()
	}}
}

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	if _, err := ui.Run(ctx, NewDashboard(NewDemoMetrics(7))); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
