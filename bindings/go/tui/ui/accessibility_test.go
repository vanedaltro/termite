package ui_test

import (
	"encoding/json"
	"reflect"
	"strconv"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Player is a media bar whose buttons are icons, named for screen readers.
type Player struct {
	ui.App
}

func NewPlayer() *Player {
	app := &Player{}
	app.Title = "Player"
	app.DisableCommandPalette = true
	return app
}

func (app *Player) Compose(c *ui.Composer) {
	c.Add(
		ui.NewButton("▶", ui.ID("play"), ui.AccessibleName("Play"),
			ui.AccessibleDescription("Starts the current track")),
		ui.NewButton("★", ui.ID("favourite"), ui.AccessibleName("Add to favourites")),
		ui.NewStatic("Ready", ui.ID("status"), ui.Live(tui.Polite)),
		ui.NewRule(ui.ID("divider"), ui.AccessibleHidden()),
		ui.NewSparkline([]float64{1, 4, 2, 8}, ui.ID("level"), ui.Role("img"),
			ui.AccessibleName("Input level")),
	)
}

func treeIDs(tree tui.AccessibilityTree) []string {
	var ids []string
	for _, node := range tree.Nodes {
		ids = append(ids, node.ID)
	}
	return ids
}

func TestWidgetOptionsNameIconButtons(t *testing.T) {
	app := NewPlayer()
	pilot := tuitest.RunTest(t, app, 40, 12)
	play := pilot.Accessible("#play")
	if play.Role != "button" || play.Name != "Play" || play.Description != "Starts the current track" {
		t.Fatalf("play: %#v", play)
	}
	if node := pilot.Accessible("#favourite"); node.Name != "Add to favourites" {
		t.Fatalf("favourite: %#v", node)
	}
	if node := pilot.Accessible("#status"); node.Role != "text" || node.Live != tui.Polite {
		t.Fatalf("status: %#v", node)
	}
	if node := pilot.Accessible("#level"); node.Role != "img" || node.Name != "Input level" {
		t.Fatalf("level: %#v", node)
	}
	divider := ui.MustQueryOne[*ui.Rule](app, "#divider")
	for _, id := range treeIDs(pilot.AccessibilityTree()) {
		if id == itoa(divider.Key()) {
			t.Fatal("the hidden rule is in the tree")
		}
	}
	if text := pilot.AccessibilityText(); text != "Screen: Player\nbutton Play\nbutton Add to favourites\n"+
		"Focus: button Play, 1 of 2 controls\n" {
		t.Fatalf("text: %q", text)
	}
	if !strings.HasPrefix(pilot.ScreenText(), "▶") {
		t.Fatalf("the icon is no longer painted: %q", pilot.ScreenText())
	}
	pilot.AssertAccessibilitySnapshot("a11y_player")
}

func TestSettersUpdateTheMountedTree(t *testing.T) {
	app := NewPlayer()
	pilot := tuitest.RunTest(t, app, 40, 6)
	button := ui.MustQueryOne[*ui.Button](app, "#favourite")
	if button.AccessibleName() != "Add to favourites" || button.Role() != "" || button.Live() != "" {
		t.Fatalf("getters: %q %q %q", button.AccessibleName(), button.Role(), button.Live())
	}
	button.SetAccessibleName("Remove from favourites")
	button.SetAccessibleDescription("In your favourites")
	pilot.Pause()
	if node := pilot.Accessible("#favourite"); node.Name != "Remove from favourites" ||
		node.Description != "In your favourites" {
		t.Fatalf("after the setters: %#v", node)
	}
	status := ui.MustQueryOne[*ui.Static](app, "#status")
	status.SetRole("status")
	status.SetLive(tui.Assertive)
	pilot.Pause()
	if node := pilot.Accessible("#status"); node.Role != "status" || node.Live != tui.Assertive {
		t.Fatalf("status: %#v", node)
	}
	button.SetAccessibleHidden(true)
	pilot.Pause()
	for _, id := range treeIDs(pilot.AccessibilityTree()) {
		if id == itoa(button.Key()) {
			t.Fatal("the hidden button is in the tree")
		}
	}
	// The full override, with a relationship by id.
	button.SetAccessible(tui.Accessibility{Name: "Favourite", DescribedBy: "status", RoleDescription: "toggle"})
	pilot.Pause()
	node := pilot.Accessible("#favourite")
	if node.Name != "Favourite" || node.RoleDescription != "toggle" ||
		!reflect.DeepEqual(node.Relations, map[string][]string{"described_by": {itoa(status.Key())}}) {
		t.Fatalf("full override: %#v", node)
	}
	button.SetAccessible(tui.Accessibility{})
	pilot.Pause()
	if node := pilot.Accessible("#favourite"); node.Name != "★" {
		t.Fatalf("cleared: %#v", node)
	}
	defer func() {
		if recover() == nil {
			t.Fatal("an unknown role was accepted")
		}
	}()
	status.SetRole("banana")
}

func TestUnknownRolesAndLiveValuesPanic(t *testing.T) {
	for name, build := range map[string]func(){
		"role":   func() { ui.Role("push-button") },
		"live":   func() { ui.Live("loud") },
		"struct": func() { ui.Accessible(tui.Accessibility{Role: "nope"}) },
	} {
		func() {
			defer func() {
				if recover() == nil {
					t.Fatalf("%s: accepted", name)
				}
			}()
			build()
		}()
	}
}

func TestWidgetsWithoutOverridesSubmitUnchangedNodes(t *testing.T) {
	app := NewForm()
	var submitted []string
	pilot := tuitest.RunTest(t, app, 40, 20)
	app.LogOperations(func(op string, fields map[string]any) {
		if op == "submit" {
			submitted = append(submitted, op)
			if strings.Contains(fmtNode(fields["root"]), "accessible") {
				t.Errorf("a node without overrides carries accessible: %v", fields["root"])
			}
		}
	})
	ui.MustQueryOne[*ui.Checkbox](app, "#bold").AddClass("x")
	pilot.Pause()
	if len(submitted) == 0 {
		t.Fatal("no submission was observed")
	}
}

func TestAnnounceAndReducedMotion(t *testing.T) {
	app := NewPlayer()
	pilot := tuitest.RunTest(t, app, 40, 6)
	pilot.AccessibilityEvents()
	app.Announce("Track saved")
	app.Announce("Disk full", ui.Assertive())
	events := pilot.AccessibilityEvents()
	want := []tui.Announcement{{Text: "Track saved", Politeness: tui.Polite},
		{Text: "Disk full", Politeness: tui.Assertive}}
	if !reflect.DeepEqual(events.Announcements, want) {
		t.Fatalf("announcements: %#v", events.Announcements)
	}
	if app.ReducedMotion() || app.ScreenReader() {
		t.Fatal("reduced motion or the screen-reader mode is on by default")
	}
	app.SetReducedMotion(true)
	if !app.ReducedMotion() {
		t.Fatal("SetReducedMotion(true) left it off")
	}
	motion := NewPlayer()
	tuitest.RunTest(t, motion, 40, 6, ui.WithReducedMotion())
	if !motion.ReducedMotion() {
		t.Fatal("WithReducedMotion left it off")
	}
}

func TestRunTestWithScreenReader(t *testing.T) {
	app := NewPlayer()
	pilot := tuitest.RunTest(t, app, 40, 6, ui.WithScreenReader())
	if !app.ScreenReader() || !app.ReducedMotion() {
		t.Fatal("the screen-reader mode is off")
	}
	// The outline describes the mounted screen, not the empty one the app
	// measured before mounting.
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
	app.Announce("Disk full", ui.Assertive())
	pilot.Pause()
	want = []tui.TranscriptLine{
		{Kind: "alert", Text: "Alert: Disk full"},
		{Kind: "focus", Text: "button Add to favourites, 2 of 2 controls"},
	}
	if lines := pilot.ScreenReaderTranscript(); !reflect.DeepEqual(lines, want) {
		t.Fatalf("after tab: %#v", lines)
	}
}

func TestHostPreferencesOnlyWhenAskedFor(t *testing.T) {
	t.Setenv("TERMITE_ACCESSIBILITY", "reduced-motion")
	t.Setenv("TERMITE_SCREEN_READER", "1")
	plain := NewPlayer()
	tuitest.RunTest(t, plain, 20, 3)
	if plain.ReducedMotion() || plain.ScreenReader() {
		t.Fatal("the environment was read without WithHostPreferences")
	}
	following := NewPlayer()
	tuitest.RunTest(t, following, 20, 3, ui.WithHostPreferences())
	if !following.ReducedMotion() || !following.ScreenReader() {
		t.Fatal("WithHostPreferences did not follow the environment")
	}
}

func itoa(key uint64) string { return strconv.FormatUint(key, 10) }

func fmtNode(node any) string {
	data, _ := json.Marshal(node)
	return string(data)
}
