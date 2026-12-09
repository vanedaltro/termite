package tui_test

import (
	"reflect"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
)

func TestComposeAndTextInputs(t *testing.T) {
	if got := tui.Compose(tui.ComposeUpdate, "かな", 3); !reflect.DeepEqual(got,
		map[string]any{"kind": "compose", "phase": "update", "text": "かな", "caret": 3}) {
		t.Fatalf("compose input: %#v", got)
	}
	if got := tui.Compose(tui.ComposeStart, "", -1); !reflect.DeepEqual(got,
		map[string]any{"kind": "compose", "phase": "start", "text": ""}) {
		t.Fatalf("compose input without a caret: %#v", got)
	}

	app := open(t)
	if err := app.Mount(tui.Column(tui.Input("ab").ID("name"))); err != nil {
		t.Fatal(err)
	}
	if err := app.Focus("name"); err != nil {
		t.Fatal(err)
	}
	key, _ := app.Key("name")
	pilot := tuitest.New(t, app)
	pilot.Compose(tui.ComposeStart, "", -1)
	if events := pilot.Compose(tui.ComposeUpdate, "漢字", 3); len(events) != 0 {
		t.Fatalf("a preedit update changes no value: %#v", events)
	}
	if line := strings.SplitN(pilot.ScreenText(), "\n", 2)[0]; !strings.HasPrefix(line, "ab漢字") {
		t.Fatalf("preedit paint: %q", line)
	}
	preedit, ok, err := app.Preedit("name")
	if err != nil || !ok || preedit != (tui.Preedit{Text: "漢字", Caret: 3}) {
		t.Fatalf("preedit: %#v %v %v", preedit, ok, err)
	}
	if value, _ := app.Value("name"); value != "ab" {
		t.Fatalf("the preedit reached the value: %q", value)
	}
	events := pilot.Compose(tui.ComposeCommit, "漢字", -1)
	if !reflect.DeepEqual(events, []tui.Event{tui.InputChanged{ID: "name", Key: key, Value: "ab漢字"}}) {
		t.Fatalf("commit: %#v", events)
	}
	if _, ok, _ := app.Preedit("name"); ok {
		t.Fatal("the commit left a preedit")
	}
	events = pilot.Text("🇧🇷")
	if !reflect.DeepEqual(events, []tui.Event{tui.InputChanged{ID: "name", Key: key, Value: "ab漢字🇧🇷"}}) {
		t.Fatalf("text: %#v", events)
	}
}
