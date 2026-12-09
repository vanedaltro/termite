// Command log_viewer follows a log file like tail -f, with a filter box and
// a minimum-level drop-down. It is a starter for the Termite ui package.
//
//	go run . /var/log/system.log
//	go run .                      # no file: a built-in demo stream
//
// Type in the filter box to keep only the lines that contain the text, pick
// a minimum level in the drop-down, press F2 to pause or resume following
// and F3 to clear the view. Ctrl+Q or Escape quits.
//
// The file is read on a session-clock timer: every PollInterval the viewer
// reads whatever was appended since the last read, so it never blocks the
// UI goroutine and the headless test can move time forward deterministically.
package main

import (
	"context"
	"fmt"
	"os"
	"os/signal"
	"regexp"
	"strings"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// PollInterval is how often the source is checked for new lines.
const PollInterval = 500 * time.Millisecond

// History is how many lines the viewer keeps in memory; older ones are dropped.
const History = 10_000

// Levels lists the severities in increasing order. A line's level is the
// first of these words it contains; lines without one count as INFO.
var Levels = []string{"DEBUG", "INFO", "WARN", "ERROR"}

var levelPattern = regexp.MustCompile(`\b(DEBUG|INFO|WARN(?:ING)?|ERROR|CRITICAL|FATAL)\b`)

// LevelOf returns the index in Levels of the line's severity.
func LevelOf(line string) int {
	switch word := levelPattern.FindString(line); {
	case word == "DEBUG":
		return 0
	case strings.HasPrefix(word, "WARN"):
		return 2
	case word == "ERROR" || word == "CRITICAL" || word == "FATAL":
		return 3
	default:
		return 1 // INFO, or no level at all
	}
}

// Source is where lines come from. Read returns the lines that arrived
// since the previous call and must not block for long: it runs on the UI
// goroutine. Wrap a slow source in a worker (App.RunWorker) instead.
type Source interface {
	Name() string
	Read() []string
}

// FileSource reads the lines appended to a file since the previous read.
// The file is reopened on every read, so rotation (the file replaced) and
// truncation (the file shrinking) restart from the top of the new contents.
type FileSource struct {
	Path    string
	offset  int64
	partial string
}

// Name reports the file's path.
func (f *FileSource) Name() string { return f.Path }

// Read returns the complete lines written since the last read.
func (f *FileSource) Read() []string {
	file, err := os.Open(f.Path)
	if err != nil {
		return nil // not created yet, or being rotated: try again next tick
	}
	defer file.Close()
	info, err := file.Stat()
	if err != nil {
		return nil
	}
	if info.Size() < f.offset {
		f.offset, f.partial = 0, ""
	}
	data := make([]byte, info.Size()-f.offset)
	n, _ := file.ReadAt(data, f.offset)
	f.offset += int64(n)
	// Keep an unfinished last line until its newline arrives.
	lines := strings.Split(f.partial+string(data[:n]), "\n")
	f.partial = lines[len(lines)-1]
	lines = lines[:len(lines)-1]
	for i, line := range lines {
		lines[i] = strings.TrimSuffix(line, "\r")
	}
	return lines
}

// DemoSource is a made-up service log, two lines per read.
type DemoSource struct{ count int }

var demoMessages = []string{
	"INFO  http  GET /api/orders 200 12ms",
	"DEBUG cache hit orders:page=1",
	"INFO  http  POST /api/orders 201 48ms",
	"WARN  db    slow query (412ms): SELECT * FROM orders",
	"INFO  auth  user 1042 signed in",
	"ERROR http  GET /api/invoices 500 upstream timed out",
	"DEBUG queue depth 3",
	"INFO  jobs  nightly-report finished in 2.4s",
}

// Name describes the source.
func (d *DemoSource) Name() string { return "demo stream" }

// Read returns the next two demo lines.
func (d *DemoSource) Read() []string {
	lines := make([]string, 2)
	for i := range lines {
		lines[i] = fmt.Sprintf("%05d %s", d.count+1, demoMessages[d.count%len(demoMessages)])
		d.count++
	}
	return lines
}

// LogViewer is the app. Its state lives on the UI goroutine, so it needs no locks.
type LogViewer struct {
	ui.App
	Source Source
	// Lines holds every line read so far (up to History); the Log shows
	// the ones that match the filter and level.
	Lines      []string
	TextFilter string
	MinLevel   int
	Shown      int
	Following  bool
	timer      *ui.Timer
}

// NewLogViewer returns a viewer of source.
func NewLogViewer(source Source) *LogViewer {
	v := &LogViewer{Source: source, Following: true}
	v.Title = "Log viewer"
	v.SubTitle = source.Name()
	return v
}

// CSS lays out the controls, the log and the status line.
func (v *LogViewer) CSS() string {
	return `
#controls { height: 3; }
#filter { width: 1fr; height: 3; border: round $panel; }
#filter:focus { border: round $accent; }
#level { width: 18; }
#log { height: 1fr; border: round $panel; }
#status { height: 1; color: $muted; }
`
}

// Bindings are function keys, so they work while the filter box has focus.
func (v *LogViewer) Bindings() []ui.Binding {
	return []ui.Binding{
		ui.Bind("f2", "toggle_follow", "Pause"),
		ui.Bind("f3", "clear", "Clear"),
		ui.Bind("ctrl+q", "quit", "Quit"),
	}
}

// Compose builds the header, the controls, the log, the status and the footer.
func (v *LogViewer) Compose(c *ui.Composer) {
	c.Add(ui.NewHeader())
	c.With(ui.NewHorizontal(ui.ID("controls")), func() {
		c.Add(ui.NewInput("", "Filter (substring, case-insensitive)", ui.ID("filter")))
		choices := make([]ui.SelectOption, len(Levels))
		for index, level := range Levels {
			choices[index] = ui.SelectOption{Label: level, Value: index}
		}
		level := ui.NewSelect(choices, ui.ID("level"))
		level.Prompt = "Level"
		level.SetSelected(0)
		c.Add(level)
	})
	log := ui.NewLog(ui.ID("log"))
	log.MaxLines = History
	c.Add(log)
	c.Add(ui.NewLabel("", ui.ID("status")))
	c.Add(ui.NewFooter())
}

// OnMount shows what the source already holds and starts polling.
func (v *LogViewer) OnMount() {
	v.poll()
	v.timer = v.SetInterval(PollInterval, v.poll)
	ui.MustQueryOne[*ui.Input](v, "#filter").Focus()
}

// poll reads new lines and appends the matching ones to the log.
func (v *LogViewer) poll() {
	lines := v.Source.Read()
	if len(lines) == 0 {
		return
	}
	v.Lines = append(v.Lines, lines...)
	if extra := len(v.Lines) - History; extra > 0 {
		v.Lines = append([]string(nil), v.Lines[extra:]...)
	}
	var matching []string
	for _, line := range lines {
		if v.matches(line) {
			matching = append(matching, line)
		}
	}
	if len(matching) > 0 {
		ui.MustQueryOne[*ui.Log](v, "#log").WriteLines(matching...)
		v.Shown += len(matching)
	}
	v.updateStatus()
}

func (v *LogViewer) matches(line string) bool {
	return LevelOf(line) >= v.MinLevel && strings.Contains(strings.ToLower(line), v.TextFilter)
}

// refilter redraws the log from the history after the filter changed.
func (v *LogViewer) refilter() {
	log := ui.MustQueryOne[*ui.Log](v, "#log")
	log.Clear()
	var matching []string
	for _, line := range v.Lines {
		if v.matches(line) {
			matching = append(matching, line)
		}
	}
	if len(matching) > 0 {
		log.WriteLines(matching...)
	}
	v.Shown = len(matching)
	v.updateStatus()
}

func (v *LogViewer) updateStatus() {
	state := "following"
	if !v.Following {
		state = "paused (F2 resumes)"
	}
	ui.MustQueryOne[*ui.Label](v, "#status").Update(
		fmt.Sprintf("%d of %d lines shown, %s", v.Shown, len(v.Lines), state))
}

// Handlers react to the filter box and the level drop-down.
func (v *LogViewer) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#filter", func(_ *ui.Context, m *ui.InputChanged) {
			v.TextFilter = strings.ToLower(strings.TrimSpace(m.Value))
			v.refilter()
		}),
		ui.On("#level", func(_ *ui.Context, m *ui.SelectChanged) {
			// Clearing the drop-down (Index -1) shows every level again.
			v.MinLevel = max(0, m.Index)
			v.refilter()
		}),
	}
}

// Actions run the F2 and F3 bindings.
func (v *LogViewer) Actions() ui.Actions {
	return ui.Actions{
		"toggle_follow": func(...any) {
			v.Following = !v.Following
			if v.Following {
				// Start a fresh polling period (a paused timer keeps its old
				// deadline) and catch up on what was written meanwhile.
				v.timer.Resume()
				v.timer.Reset()
				v.poll()
			} else {
				v.timer.Pause()
			}
			v.updateStatus()
		},
		"clear": func(...any) {
			// Forget the lines read so far; new lines keep arriving.
			v.Lines = nil
			v.refilter()
		},
	}
}

func main() {
	var source Source = &DemoSource{}
	if len(os.Args) > 1 {
		source = &FileSource{Path: os.Args[1]}
	}
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	if _, err := ui.Run(ctx, NewLogViewer(source)); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
