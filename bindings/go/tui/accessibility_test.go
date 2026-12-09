package tui_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/termitetest"
	"github.com/vanedaltro/termite/bindings/go/tui"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
)

// player is a media bar whose buttons are icons, named for screen readers.
func player() tui.Node {
	return tui.Column(
		tui.Button("▶").ID("play").Accessible(tui.Accessibility{
			Name: "Play", Description: "Starts the current track"}),
		tui.Button("★").ID("favourite").AccessibleName("Add to favourites"),
		tui.Label("Ready").ID("status").Accessible(tui.Accessibility{Live: tui.Polite, DescribedBy: "hint"}),
		tui.Rule().ID("divider").Accessible(tui.Accessibility{Hidden: true}),
		tui.Label("Volume keys change the level").ID("hint"),
	)
}

func TestNodesCarryAccessibilityOverrides(t *testing.T) {
	encoded, err := tui.JSON(player())
	if err != nil {
		t.Fatal(err)
	}
	var tree struct {
		Children []map[string]any `json:"children"`
	}
	if err := json.Unmarshal(encoded, &tree); err != nil {
		t.Fatal(err)
	}
	want := []any{
		map[string]any{"name": "Play", "description": "Starts the current track"},
		map[string]any{"name": "Add to favourites"},
		// The relationship id resolves to the hint's key, allocated after it.
		map[string]any{"live": "polite", "described_by": float64(6)},
		map[string]any{"hidden": true},
		nil,
	}
	for index, child := range tree.Children {
		if got := child["accessible"]; !reflect.DeepEqual(got, want[index]) {
			t.Fatalf("child %d accessible = %#v, want %#v", index, got, want[index])
		}
	}
	plain, _ := tui.JSON(tui.Column(tui.Button("OK"), tui.Label("x").Accessible(tui.Accessibility{})))
	if strings.Contains(string(plain), "accessible") {
		t.Fatalf("nodes without overrides changed: %s", plain)
	}
	defer func() {
		if recover() == nil {
			t.Fatal("an unknown role was accepted")
		}
	}()
	tui.Button("x").Accessible(tui.Accessibility{Role: "push-button"})
}

func TestAccessibilityQueriesAndAnnouncements(t *testing.T) {
	app := open(t, tui.WithSize(40, 6), tui.WithTitle("Player"))
	if err := app.Mount(player()); err != nil {
		t.Fatal(err)
	}
	pilot := tuitest.New(t, app)
	play := pilot.Accessible("play")
	if play.Role != "button" || play.Name != "Play" || play.Description != "Starts the current track" ||
		!play.State("focused") {
		t.Fatalf("play: %#v", play)
	}
	tree := pilot.AccessibilityTree()
	hint, _ := app.Key("hint")
	status, ok := tree.Node(mustKey(t, app, "status"))
	if !ok || status.Live != tui.Polite || !reflect.DeepEqual(status.Relations,
		map[string][]string{"described_by": {itoa(hint)}}) {
		t.Fatalf("status: %#v", status)
	}
	if _, ok := tree.Node(mustKey(t, app, "divider")); ok {
		t.Fatal("the hidden rule is in the tree")
	}
	if text := pilot.AccessibilityText(); text != "Screen: Player\nbutton Play\nbutton Add to favourites\n"+
		"Focus: button Play, 1 of 2 controls\n" {
		t.Fatalf("text: %q", text)
	}
	if _, err := app.AccessibilityEvents(); err != nil {
		t.Fatal(err)
	}
	if err := app.Announce("Saved", ""); err != nil {
		t.Fatal(err)
	}
	if err := app.Announce("Disk full", tui.Assertive); err != nil {
		t.Fatal(err)
	}
	if app.Announce("", tui.Polite) == nil || app.Announce("x", tui.LiveOff) == nil {
		t.Fatal("an empty or off announcement was accepted")
	}
	events, err := app.AccessibilityEvents()
	if err != nil {
		t.Fatal(err)
	}
	want := []tui.Announcement{{Text: "Saved", Politeness: tui.Polite}, {Text: "Disk full", Politeness: tui.Assertive}}
	if !reflect.DeepEqual(events.Announcements, want) {
		t.Fatalf("announcements: %#v", events.Announcements)
	}
	if on, err := app.ReducedMotion(); err != nil || on {
		t.Fatalf("reduced motion: %v %v", on, err)
	}
	if err := app.SetReducedMotion(true); err != nil {
		t.Fatal(err)
	}
	if on, _ := app.ReducedMotion(); !on {
		t.Fatal("reduced motion stayed off")
	}
	if on, _ := app.ScreenReader(); on {
		t.Fatal("the screen-reader mode is on without WithScreenReader")
	}
}

func TestWithScreenReaderWritesTheTranscript(t *testing.T) {
	app := open(t, tui.WithSize(40, 6), tui.WithTitle("Player"), tui.WithScreenReader())
	// Measuring the screen before mounting does not use up the outline.
	if _, err := app.Call("inspect", nil); err != nil {
		t.Fatal(err)
	}
	if err := app.Mount(player()); err != nil {
		t.Fatal(err)
	}
	pilot := tuitest.New(t, app)
	want := []tui.TranscriptLine{
		{Kind: "screen", Text: "Screen: Player"},
		{Kind: "outline", Text: "button Play"},
		{Kind: "outline", Text: "button Add to favourites"},
		{Kind: "focus", Text: "Focus: button Play, 1 of 2 controls"},
	}
	if lines := pilot.ScreenReaderTranscript(); !reflect.DeepEqual(lines, want) {
		t.Fatalf("outline: %#v", lines)
	}
	pilot.Press("tab")
	if err := app.Announce("Disk full", tui.Assertive); err != nil {
		t.Fatal(err)
	}
	want = []tui.TranscriptLine{
		{Kind: "alert", Text: "Alert: Disk full"},
		{Kind: "focus", Text: "button Add to favourites, 2 of 2 controls"},
	}
	if lines := pilot.ScreenReaderTranscript(); !reflect.DeepEqual(lines, want) {
		t.Fatalf("after tab: %#v", lines)
	}
	if on, _ := app.ReducedMotion(); !on {
		t.Fatal("the screen-reader mode leaves reduced motion off")
	}
}

func TestHostPreferencesAreReadOnlyWhenAskedFor(t *testing.T) {
	t.Setenv("TERMITE_ACCESSIBILITY", "reduced-motion")
	t.Setenv("TERMITE_SCREEN_READER", "1")
	state := func(options ...tui.Option) [2]bool {
		app := open(t, options...)
		motion, err := app.ReducedMotion()
		if err != nil {
			t.Fatal(err)
		}
		reader, err := app.ScreenReader()
		if err != nil {
			t.Fatal(err)
		}
		return [2]bool{motion, reader}
	}
	if got := state(); got != [2]bool{false, false} {
		t.Fatalf("without opting in: %v", got)
	}
	if got := state(tui.WithHostPreferences()); got != [2]bool{true, true} {
		t.Fatalf("with host preferences: %v", got)
	}
	if got := state(tui.WithReducedMotion()); got != [2]bool{true, false} {
		t.Fatalf("with reduced motion: %v", got)
	}
	// The options merge into a transport options document.
	document := []byte(`{"version":1,"options":{"backend":"memory","viewport":{"kind":"headless","columns":20,"rows":3},"accessibility":{"reduced_motion":true}}}`)
	if got := state(tui.WithTransportOptions(document), tui.WithScreenReader()); got != [2]bool{true, true} {
		t.Fatalf("with transport options: %v", got)
	}
}

func TestAccessibilitySnapshots(t *testing.T) {
	app := open(t, tui.WithSize(40, 6), tui.WithTitle("Player"))
	if err := app.Mount(player()); err != nil {
		t.Fatal(err)
	}
	pilot := tuitest.New(t, app)
	// testdata/snapshots/a11y_player_scene.a11y.txt and .a11y.json.
	pilot.AssertAccessibilitySnapshot("a11y_player_scene")

	dir := t.TempDir()
	if _, err := termitetest.CheckAccessibility(app.Session(), "star", termitetest.Options{Dir: dir, Update: termitetest.Never}); err == nil {
		t.Fatal("a missing snapshot passed")
	}
	if outcome, err := termitetest.CheckAccessibility(app.Session(), "star", termitetest.Options{Dir: dir, Update: termitetest.New}); err != nil || outcome != "created" {
		t.Fatalf("record: %q %v", outcome, err)
	}
	if err := app.Mount(tui.Column(tui.Button("☆").ID("play").AccessibleName("Unstar"))); err != nil {
		t.Fatal(err)
	}
	_, err := termitetest.CheckAccessibility(app.Session(), "star", termitetest.Options{Dir: dir, Update: termitetest.Never})
	mismatch, ok := err.(*termitetest.Mismatch)
	if !ok || !strings.Contains(mismatch.Diff, "-button Play\n") || !strings.Contains(mismatch.Diff, "+button Unstar\n") {
		t.Fatalf("mismatch: %v", err)
	}
	if _, err := os.Stat(filepath.Join(dir, "star.a11y.txt.new")); err != nil {
		t.Fatal(err)
	}
}

func mustKey(t *testing.T, app *tui.App, id string) string {
	t.Helper()
	key, ok := app.Key(id)
	if !ok {
		t.Fatalf("no key for %q", id)
	}
	return itoa(key)
}

func itoa(key uint64) string {
	data, _ := json.Marshal(key)
	return string(data)
}
