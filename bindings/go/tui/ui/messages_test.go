package ui_test

import (
	"errors"
	"reflect"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Ping is a custom message.
type Ping struct {
	ui.MessageBase
	N int
}

// Quiet is a custom message that does not bubble.
type Quiet struct{ ui.MessageBase }

func (*Quiet) Bubbles() bool { return false }

// Box is a container that records the messages passing through it.
type Box struct {
	*ui.Vertical
	log  *[]string
	stop bool
}

func (b *Box) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("", func(ctx *ui.Context, m *ui.ButtonPressed) {
			*b.log = append(*b.log, "box:"+m.Button.ID())
			if b.stop {
				m.Stop()
			}
		}),
		ui.On("", func(ctx *ui.Context, m *Ping) { *b.log = append(*b.log, "box:ping") }),
		ui.On("", func(ctx *ui.Context, m *Quiet) { *b.log = append(*b.log, "box:quiet") }),
	}
}

type Router struct {
	ui.App
	log     []string
	box     *Box
	prevent bool
}

func NewRouter() *Router {
	app := &Router{}
	app.DisableCommandPalette = true
	app.box = &Box{Vertical: ui.NewVertical(ui.ID("box"), ui.Classes("outer")), log: &app.log}
	return app
}

func (app *Router) Compose(c *ui.Composer) {
	c.With(app.box, func() {
		c.Add(ui.NewButton("Save", ui.ID("save"), ui.Classes("primary")))
		c.Add(ui.NewButton("Quit", ui.ID("quit"), ui.ButtonAction("app.quit")))
		c.Add(ui.NewLabel("x", ui.ID("label")))
	})
}

func (app *Router) Handlers() []ui.Handler {
	record := func(name string) func(*ui.Context, *ui.ButtonPressed) {
		return func(ctx *ui.Context, m *ui.ButtonPressed) {
			app.log = append(app.log, name)
			if ctx.App != &app.App || ctx.Node != ui.DOMNode(app) {
				app.log = append(app.log, "wrong context")
			}
			if app.prevent {
				m.PreventDefault()
			}
		}
	}
	return []ui.Handler{
		ui.On("#save", record("app:#save")),
		ui.On(".primary", record("app:.primary")),
		ui.On("Button", record("app:Button")),
		ui.On("#box > Button#quit", record("app:child")),
		ui.On(".outer #quit", record("app:descendant")),
		ui.On("#label, #nothing", record("app:never")),
		ui.On("", func(ctx *ui.Context, m *Ping) { app.log = append(app.log, "app:ping") }),
		ui.On("", func(ctx *ui.Context, m *Quiet) { app.log = append(app.log, "app:quiet") }),
	}
}

func TestMessagesBubbleThroughSelectorsToTheApp(t *testing.T) {
	app := NewRouter()
	pilot := tuitest.RunTest(t, app, 30, 5)
	pilot.Click("#save")
	want := []string{"box:save", "app:#save", "app:.primary", "app:Button"}
	if !reflect.DeepEqual(app.log, want) {
		t.Fatalf("log %v, want %v", app.log, want)
	}
	app.log = nil
	app.box.stop = true
	pilot.Click("#save")
	if !reflect.DeepEqual(app.log, []string{"box:save"}) {
		t.Fatalf("Stop let the message bubble: %v", app.log)
	}
	app.log = nil
	app.box.stop = false
	app.box.PostMessage(&Ping{N: 1})
	app.box.PostMessage(&Quiet{})
	pilot.Pause()
	if !reflect.DeepEqual(app.log, []string{"box:ping", "app:ping", "box:quiet"}) {
		t.Fatalf("custom messages %v", app.log)
	}
}

func TestPreventDefaultSkipsTheButtonAction(t *testing.T) {
	app := NewRouter()
	app.prevent = true
	pilot := tuitest.RunTest(t, app, 30, 5)
	ui.MustQueryOne[*ui.Button](app, "#quit").Press()
	pilot.Pause()
	want := []string{"box:quit", "app:Button", "app:child", "app:descendant"}
	if !reflect.DeepEqual(app.log, want) || pilot.Exited() {
		t.Fatalf("log %v, exited %v", app.log, pilot.Exited())
	}
	app.prevent = false
	ui.MustQueryOne[*ui.Button](app, "#quit").Press()
	pilot.Pause()
	if !pilot.Exited() {
		t.Fatal("the button's app.quit action did not run")
	}
}

func TestQueriesReportMissingAndMistypedWidgets(t *testing.T) {
	app := NewRouter()
	tuitest.RunTest(t, app, 30, 5)
	if _, err := ui.QueryOne[*ui.Label](app, "#missing"); !errors.Is(err, ui.ErrNoMatches) {
		t.Fatalf("missing: %v", err)
	}
	if _, err := ui.QueryOne[*ui.Label](app, "#save"); !errors.Is(err, ui.ErrWrongType) {
		t.Fatalf("mistyped: %v", err)
	}
	if got := len(ui.Query[*ui.Button](app, "")); got != 2 {
		t.Fatalf("%d buttons", got)
	}
	if got := len(ui.Query[ui.Element](app, "Vertical Button")); got != 2 {
		t.Fatalf("%d descendant buttons", got)
	}
	if _, err := ui.MatchSelector("#a!", app.box); err == nil {
		t.Fatal("a bad selector must fail")
	}
	func() {
		defer func() {
			if recover() == nil {
				t.Fatal("On with a bad selector must panic")
			}
		}()
		ui.On("##", func(*ui.Context, *Ping) {})
	}()
}

// Typist records the keys that reach a focused input and its container.
type Typist struct {
	ui.App
	keys []string
}

func (app *Typist) Compose(c *ui.Composer) {
	c.Add(ui.NewButton("b", ui.ID("b")))
}

func (app *Typist) Handlers() []ui.Handler {
	return []ui.Handler{ui.On("", func(ctx *ui.Context, m *ui.KeyPressed) {
		control := ""
		if m.Control() != nil {
			control = m.Control().(interface{ ID() string }).ID()
		}
		app.keys = append(app.keys, m.Key+"@"+control+"="+m.Character)
	})}
}

func TestUnboundKeysReachTheFocusedWidgetAndBubble(t *testing.T) {
	app := &Typist{}
	app.DisableCommandPalette = true
	pilot := tuitest.RunTest(t, app, 20, 3)
	ui.MustQueryOne[*ui.Button](app, "#b").Focus()
	pilot.Pause()
	pilot.Press("x", "ctrl+x", "f2", "pagedown", "space")
	want := []string{"x@b=x", "ctrl+x@b=", "f2@b=", "pagedown@b=", "space@b= "}
	if !reflect.DeepEqual(app.keys, want) {
		t.Fatalf("keys %v, want %v", app.keys, want)
	}
}

func TestTypeSelectorsBecomeClassSelectors(t *testing.T) {
	css := `Stopwatch Button:focus, button > #x.y { color: $accent; } /* Note */ Label { content: "Text {"; }`
	want := `.Stopwatch .Button:focus, button > #x.y { color: $accent; } /* Note */ .Label { content: "Text {"; }`
	if got := ui.RewriteTypeSelectors(css); got != want {
		t.Fatalf("rewrote\n%s\nwant\n%s", got, want)
	}
	if got := ui.RewriteTypeSelectors("#a { b: c; }\n"); got != "#a { b: c; }\n" {
		t.Fatalf("rewrote %q", got)
	}
	if !strings.Contains(ui.RewriteTypeSelectors("Screen{x:y}"), ".Screen{") {
		t.Fatal("a selector without spaces")
	}
}

func TestParseActionReadsLiteralArguments(t *testing.T) {
	namespace, name, args, err := ui.ParseAction(`app.notify('hi, there', "T", 3, 2.5, True, None)`)
	if err != nil || namespace != "app" || name != "notify" {
		t.Fatalf("%q %q %v", namespace, name, err)
	}
	if want := []any{"hi, there", "T", 3, 2.5, true, nil}; !reflect.DeepEqual(args, want) {
		t.Fatalf("args %#v", args)
	}
	if _, _, _, err := ui.ParseAction("bad action!"); err == nil {
		t.Fatal("a bad action must fail")
	}
	if _, _, _, err := ui.ParseAction("set(x)"); err == nil {
		t.Fatal("a bare word argument must fail")
	}
}
