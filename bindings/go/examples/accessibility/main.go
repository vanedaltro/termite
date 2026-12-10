// Command accessibility shows icon-only buttons named for screen readers
// (ABI 1.140 and 1.146).
//
// The buttons draw "▶" and "★"; their accessible names say what they do.
// Run it in a terminal and press Enter on a button to hear an announcement,
// or opt in to the screen-reader transcript with TERMITE_SCREEN_READER=1.
// --headless prints the accessibility replies the consumer checks compare.
// The ui layer writes the same with ui.NewButton("▶",
// ui.AccessibleName("Play")) and App.Announce.
package main

import (
	"encoding/json"
	"fmt"
	"os"
	"time"

	"github.com/vanedaltro/termite/bindings/go"
)

func request(session *termite.Session, fields map[string]any) (string, error) {
	data, err := json.Marshal(fields)
	if err != nil {
		return "", err
	}
	reply, err := session.Runtime(data)
	return string(reply), err
}

func button(key uint64, text string, action uint64, accessible map[string]any) map[string]any {
	return map[string]any{"kind": "button", "key": key, "text": text, "action": action, "accessible": accessible}
}

func mount(session *termite.Session) error {
	if _, err := request(session, map[string]any{"op": "set_title", "title": "Player"}); err != nil {
		return err
	}
	_, err := request(session, map[string]any{"op": "submit", "root": map[string]any{
		"kind": "column", "key": 1, "children": []any{
			button(2, "▶", 1, map[string]any{"name": "Play", "description": "Starts the current track"}),
			button(3, "★", 2, map[string]any{"name": "Add to favourites"}),
			map[string]any{"kind": "label", "key": 4, "text": "Ready", "accessible": map[string]any{"live": "polite"}},
		}}})
	return err
}

func headless(session *termite.Session) error {
	if err := mount(session); err != nil {
		return err
	}
	tab := map[string]any{"op": "inject_interaction", "input": map[string]any{"kind": "key", "key": "tab", "phase": "press"}}
	for _, step := range []struct {
		fields map[string]any
		print  bool
	}{
		{map[string]any{"op": "accessibility_text"}, true},
		{map[string]any{"op": "accessibility_tree", "root": 3, "bounds": false}, true},
		{map[string]any{"op": "accessibility_events"}, true},
		{tab, false},
		{map[string]any{"op": "poll_interaction", "timeout_ms": 0}, false},
		{map[string]any{"op": "announce", "text": "Added to favourites", "politeness": "polite"}, true},
		{map[string]any{"op": "accessibility_events"}, true},
		{map[string]any{"op": "reduced_motion"}, true},
		{map[string]any{"op": "screen_reader", "enabled": true}, true},
		{map[string]any{"op": "screen_reader_transcript"}, true},
	} {
		reply, err := request(session, step.fields)
		if err != nil {
			return err
		}
		if step.print {
			fmt.Println(reply)
		}
	}
	return nil
}

func live(session *termite.Session) error {
	if err := mount(session); err != nil {
		return err
	}
	for {
		if err := session.Draw(); err != nil {
			return err
		}
		event, err := session.Poll(250 * time.Millisecond)
		if err != nil || event.Kind == termite.Quit {
			return err
		}
		if event.Kind == termite.Action {
			text := "Added to favourites"
			if event.Action == 1 {
				text = "Playing"
			}
			if _, err := request(session, map[string]any{"op": "announce", "text": text}); err != nil {
				return err
			}
		}
	}
}

func run(scripted bool) (result error) {
	var session *termite.Session
	var err error
	if scripted {
		session, err = termite.Open(true, 40, 6)
	} else {
		// The environment (TERMITE_SCREEN_READER, TERMITE_ACCESSIBILITY) is
		// read only because the options ask for it.
		session, err = termite.OpenWithOptions([]byte(`{"version":1,"options":{"backend":"crossterm",` +
			`"viewport":{"kind":"fullscreen"},"accessibility":{"environment":true}}}`))
	}
	if err != nil {
		return err
	}
	defer func() {
		if err := session.Close(); result == nil {
			result = err
		}
	}()
	if scripted {
		return headless(session)
	}
	return live(session)
}

func main() {
	if err := run(len(os.Args) == 2 && os.Args[1] == "--headless"); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
