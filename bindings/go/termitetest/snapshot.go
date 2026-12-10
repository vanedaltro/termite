// Package termitetest compares Termite frames with stored snapshot files in Go tests.
//
//	func TestGreeting(t *testing.T) {
//		session, _ := termite.Open(true, 20, 3)
//		defer session.Close()
//		session.Runtime([]byte(`{"op":"submit","root":{"kind":"label","key":1,"text":"Hello"}}`))
//		termitetest.AssertSnapshot(t, session, "greeting")
//	}
//
// The snapshot text comes from the shared runtime's snapshot_text request, so
// a scene produces byte-identical files from Go, Rust, Python and every other
// binding. Snapshots are stored as NAME.snap in testdata/snapshots unless
// Options.Dir is set. On a mismatch, the current frame is written to
// NAME.snap.new and a side-by-side HTML report to NAME.diff.html.
//
// Set TERMITE_UPDATE_SNAPSHOTS=1 to accept the current frames; "new" records
// only missing snapshots and "0" compares only. When it is unset, missing
// snapshots are recorded unless CI is set.
package termitetest

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	termite "github.com/vanedaltro/termite/bindings/go"
)

// Update modes.
const (
	Never  = "never"
	New    = "new"
	Always = "always"
)

// Options select the snapshot directory, an SVG companion and the update mode.
type Options struct {
	// Dir defaults to testdata/snapshots.
	Dir string
	// SVG also stores and compares NAME.svg.
	SVG bool
	// Update is Never, New or Always; empty reads the environment.
	Update string
}

// Mismatch reports a stored snapshot that differs from the current frame or is missing.
type Mismatch struct {
	Name, Path, NewPath, ReportPath string
	Missing                         bool
	DifferingCells                  int
	Diff                            string
}

// Error describes the mismatch: the paths, the cell diff or report, and how
// to accept the new frame.
func (m *Mismatch) Error() string {
	if m.Missing {
		return fmt.Sprintf("snapshot `%s` is missing: %s\nactual frame: %s\nrun with TERMITE_UPDATE_SNAPSHOTS=1 to record it",
			m.Name, m.Path, m.NewPath)
	}
	if m.ReportPath == "" {
		return fmt.Sprintf("snapshot `%s` does not match %s\n%sactual: %s\nrun with TERMITE_UPDATE_SNAPSHOTS=1 to accept it",
			m.Name, m.Path, m.Diff, m.NewPath)
	}
	return fmt.Sprintf("snapshot `%s` does not match %s\n%sactual frame: %s\nside-by-side report: %s\nrun with TERMITE_UPDATE_SNAPSHOTS=1 to accept the new frame",
		m.Name, m.Path, m.Diff, m.NewPath, m.ReportPath)
}

// updateMode resolves the mode from TERMITE_UPDATE_SNAPSHOTS and CI values.
func updateMode(update, ci string) string {
	switch strings.ToLower(strings.TrimSpace(update)) {
	case "1", "true", "yes", "always":
		return Always
	case "new":
		return New
	case "0", "false", "no", "never":
		return Never
	}
	switch strings.ToLower(strings.TrimSpace(ci)) {
	case "", "0", "false":
		return New
	}
	return Never
}

func call(session *termite.Session, request map[string]any, reply any) error {
	data, err := json.Marshal(request)
	if err != nil {
		return err
	}
	answer, err := session.Runtime(data)
	if err != nil {
		return err
	}
	return json.Unmarshal(answer, reply)
}

// SnapshotText returns the session's current frame as snapshot text.
func SnapshotText(session *termite.Session) (string, error) {
	var reply struct {
		Version int    `json:"version"`
		Text    string `json:"text"`
	}
	if err := call(session, map[string]any{"op": "snapshot_text"}, &reply); err != nil {
		return "", err
	}
	if reply.Version != 1 {
		return "", fmt.Errorf("unsupported snapshot version %d", reply.Version)
	}
	return reply.Text, nil
}

type comparison struct {
	DifferingCells int    `json:"differing_cells"`
	Diff           string `json:"diff"`
	Report         string `json:"report"`
}

var validName = regexp.MustCompile(`^[A-Za-z0-9_-][A-Za-z0-9_.-]*$`)

func write(path string, data []byte) error {
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return err
	}
	return os.WriteFile(path, data, 0o644)
}

func remove(path string) error {
	if err := os.Remove(path); err != nil && !errors.Is(err, os.ErrNotExist) {
		return err
	}
	return nil
}

// Check compares the current frame with the snapshot name and returns
// "matched", "created" or "updated", or a *Mismatch or other error.
func Check(session *termite.Session, name string, options Options) (string, error) {
	if !validName.MatchString(name) {
		return "", fmt.Errorf("snapshot name %q must be non-empty ASCII letters, digits, '-', '_' or '.'", name)
	}
	dir := options.Dir
	if dir == "" {
		dir = filepath.Join("testdata", "snapshots")
	}
	mode := options.Update
	if mode == "" {
		mode = updateMode(os.Getenv("TERMITE_UPDATE_SNAPSHOTS"), os.Getenv("CI"))
	}
	if mode != Never && mode != New && mode != Always {
		return "", fmt.Errorf("unknown update mode %q", mode)
	}
	text, err := SnapshotText(session)
	if err != nil {
		return "", err
	}
	type artifact struct{ file, data string }
	artifacts := []artifact{{name + ".snap", text}}
	if options.SVG {
		var reply struct {
			SVG string `json:"svg"`
		}
		if err := call(session, map[string]any{"op": "snapshot_svg"}, &reply); err != nil {
			return "", err
		}
		artifacts = append(artifacts, artifact{name + ".svg", reply.SVG})
	}
	outcome := "matched"
	var failure *Mismatch
	report := filepath.Join(dir, name+".diff.html")
	for _, item := range artifacts {
		path, newPath := filepath.Join(dir, item.file), filepath.Join(dir, item.file+".new")
		actual := []byte(item.data)
		stored, err := os.ReadFile(path)
		missing := errors.Is(err, os.ErrNotExist)
		if err != nil && !missing {
			return "", err
		}
		switch {
		case !missing && bytes.Equal(stored, actual):
			err = remove(newPath)
		case missing && mode != Never:
			if err = write(path, actual); err == nil {
				err = remove(newPath)
			}
			outcome = "created"
		case !missing && mode == Always:
			if err = write(path, actual); err == nil {
				err = remove(newPath)
			}
			if outcome == "matched" {
				outcome = "updated"
			}
		case missing:
			err = write(newPath, actual)
			if failure == nil {
				failure = &Mismatch{Name: name, Path: path, NewPath: newPath, Missing: true}
			}
		default:
			err = write(newPath, actual)
			diff := comparison{Diff: "the SVG rendering differs\n"}
			if strings.HasSuffix(item.file, ".snap") && err == nil {
				err = call(session, map[string]any{"op": "snapshot_diff", "expected": string(stored),
					"actual": item.data, "name": name}, &diff)
			}
			if failure == nil || failure.Missing {
				failure = &Mismatch{Name: name, Path: path, NewPath: newPath, ReportPath: report,
					DifferingCells: diff.DifferingCells, Diff: diff.Diff}
			}
		}
		if err != nil {
			return "", err
		}
	}
	if failure == nil {
		return outcome, remove(report)
	}
	if failure.Missing {
		if err := remove(report); err != nil {
			return "", err
		}
		return "", failure
	}
	expected, _ := os.ReadFile(filepath.Join(dir, name+".snap"))
	var diff comparison
	if err := call(session, map[string]any{"op": "snapshot_diff", "expected": string(expected),
		"actual": text, "name": name}, &diff); err != nil {
		return "", err
	}
	if err := write(report, []byte(diff.Report)); err != nil {
		return "", err
	}
	return "", failure
}

// AssertSnapshot fails the test with a readable cell diff when the current
// frame differs from the stored snapshot name.
func AssertSnapshot(t testing.TB, session *termite.Session, name string, options ...Options) {
	t.Helper()
	var chosen Options
	if len(options) > 0 {
		chosen = options[0]
	}
	if _, err := Check(session, name, chosen); err != nil {
		t.Fatal(err)
	}
}
