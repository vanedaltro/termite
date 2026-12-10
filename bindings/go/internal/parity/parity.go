// Package parity runs the input scripts the repository shares between the
// Go and Python application layers (tests/parity) and compares their
// frames. It is internal: the examples' tests use it, and it is not part
// of the module's API.
package parity

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Script is an input script shared with other languages' tests: a screen
// size and steps such as {"press": "+"}, {"type": "abc"}, {"paste": "x"},
// {"click": "#dec"}, {"advance": 3.25} (seconds) or {"input": {...}}.
type Script struct {
	App     string           `json:"app"`
	Columns int              `json:"columns"`
	Rows    int              `json:"rows"`
	Steps   []map[string]any `json:"steps"`
}

// LoadScript reads a JSON script.
func LoadScript(path string) (Script, error) {
	var script Script
	data, err := os.ReadFile(path)
	if err != nil {
		return script, err
	}
	err = json.Unmarshal(data, &script)
	return script, err
}

// ScriptFrames runs script against root headless and returns every frame
// in the format tests/python/test_app_parity.py writes: "== start" and
// then "== step N" before each frame's snapshot text. onAdvance, if not
// nil, runs before each advance step (to move a fake clock along).
func ScriptFrames(t testing.TB, root ui.AppElement, script Script, onAdvance func(time.Duration)) string {
	t.Helper()
	pilot := tuitest.RunTest(t, root, script.Columns, script.Rows)
	var out strings.Builder
	out.WriteString("== start\n" + pilot.Snapshot())
	for index, step := range script.Steps {
		switch {
		case step["press"] != nil:
			pilot.Press(step["press"].(string))
		case step["type"] != nil:
			pilot.Type(step["type"].(string))
		case step["paste"] != nil:
			pilot.Paste(step["paste"].(string))
		case step["click"] != nil:
			pilot.Click(step["click"].(string))
		case step["input"] != nil:
			pilot.Send(step["input"].(map[string]any))
		case step["advance"] != nil:
			duration := time.Duration(step["advance"].(float64) * float64(time.Second))
			if onAdvance != nil {
				onAdvance(duration)
			}
			pilot.Advance(duration)
		default:
			t.Fatalf("parity: unknown script step %v", step)
		}
		fmt.Fprintf(&out, "== step %d\n%s", index+1, pilot.Snapshot())
	}
	return out.String()
}

// AssertFrames fails the test at the first frame that differs from the
// frames stored at path (see ScriptFrames).
func AssertFrames(t testing.TB, path, actual string) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	expected := string(data)
	if expected == actual {
		return
	}
	want, got := strings.Split(expected, "== "), strings.Split(actual, "== ")
	for index := 1; index < len(want) && index < len(got); index++ {
		if want[index] != got[index] {
			t.Fatalf("frame %d differs from %s:\n--- expected\n%s\n--- actual\n%s", index-1, path, want[index], got[index])
		}
	}
	t.Fatalf("%s holds %d frames, the script drew %d", path, len(want)-1, len(got)-1)
}
