package termitetest

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	termite "github.com/vanedaltro/termite/bindings/go"
)

// AccessibilityText returns the linear rendering a screen reader hears
// (the accessibility_text request, ABI 1.140).
func AccessibilityText(session *termite.Session) (string, error) {
	var reply struct {
		Text string `json:"text"`
	}
	err := call(session, map[string]any{"op": "accessibility_text"}, &reply)
	return reply.Text, err
}

// AccessibilityTreeJSON returns the accessibility tree without cell bounds,
// indented with sorted keys as the snapshot files store it.
func AccessibilityTreeJSON(session *termite.Session) (string, error) {
	data, err := json.Marshal(map[string]any{"op": "accessibility_tree", "bounds": false})
	if err != nil {
		return "", err
	}
	raw, err := session.Runtime(data)
	if err != nil {
		return "", err
	}
	return indentJSON(raw)
}

// indentJSON re-encodes a JSON document with two-space indentation,
// sorted keys, unescaped HTML characters and number literals kept as
// written, ending with a newline.
func indentJSON(raw []byte) (string, error) {
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	var value any
	if err := decoder.Decode(&value); err != nil {
		return "", err
	}
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	if err := encoder.Encode(value); err != nil {
		return "", err
	}
	return out.String(), nil
}

func sameJSON(a, b []byte) bool {
	var left, right any
	return json.Unmarshal(a, &left) == nil && json.Unmarshal(b, &right) == nil &&
		reflect.DeepEqual(left, right)
}

// lineDiff is a unified-style line diff of two texts.
func lineDiff(expected, actual string) string {
	a := strings.SplitAfter(expected, "\n")
	b := strings.SplitAfter(actual, "\n")
	// Longest common subsequence table, small inputs only.
	lcs := make([][]int, len(a)+1)
	for i := range lcs {
		lcs[i] = make([]int, len(b)+1)
	}
	for i := len(a) - 1; i >= 0; i-- {
		for j := len(b) - 1; j >= 0; j-- {
			if a[i] == b[j] {
				lcs[i][j] = lcs[i+1][j+1] + 1
			} else {
				lcs[i][j] = max(lcs[i+1][j], lcs[i][j+1])
			}
		}
	}
	var out strings.Builder
	line := func(prefix, text string) {
		if text == "" {
			return
		}
		out.WriteString(prefix + strings.TrimSuffix(text, "\n") + "\n")
	}
	i, j := 0, 0
	for i < len(a) || j < len(b) {
		switch {
		case i < len(a) && j < len(b) && a[i] == b[j]:
			i, j = i+1, j+1
		case j < len(b) && (i == len(a) || lcs[i][j+1] >= lcs[i+1][j]):
			line("+", b[j])
			j++
		default:
			line("-", a[i])
			i++
		}
	}
	return out.String()
}

// CheckAccessibility compares what assistive technology sees with the
// snapshot name: the screen-reader text in NAME.a11y.txt and the
// accessibility tree without bounds in NAME.a11y.json. Trees compare as
// JSON values, so a tree stored by another binding matches. It returns
// "matched", "created" or "updated", or a *Mismatch whose Diff lists the
// changed lines. Options.SVG is ignored.
func CheckAccessibility(session *termite.Session, name string, options Options) (string, error) {
	if !validName.MatchString(name) {
		return "", fmt.Errorf("snapshot name %q must be non-empty ASCII letters, digits, '-', '_' or '.'", name)
	}
	dir := options.Dir
	if dir == "" {
		dir = filepath.Join("testdata", "snapshots")
	}
	mode := options.Update
	if mode == "" {
		mode = UpdateMode(os.Getenv("TERMITE_UPDATE_SNAPSHOTS"), os.Getenv("CI"))
	}
	if mode != Never && mode != New && mode != Always {
		return "", fmt.Errorf("unknown update mode %q", mode)
	}
	text, err := AccessibilityText(session)
	if err != nil {
		return "", err
	}
	tree, err := AccessibilityTreeJSON(session)
	if err != nil {
		return "", err
	}
	outcome := "matched"
	var failure *Mismatch
	for _, item := range []struct {
		file, data string
		json       bool
	}{{name + ".a11y.txt", text, false}, {name + ".a11y.json", tree, true}} {
		path, newPath := filepath.Join(dir, item.file), filepath.Join(dir, item.file+".new")
		actual := []byte(item.data)
		stored, err := os.ReadFile(path)
		missing := errors.Is(err, os.ErrNotExist)
		if err != nil && !missing {
			return "", err
		}
		equal := !missing && (bytes.Equal(stored, actual) || item.json && sameJSON(stored, actual))
		switch {
		case equal:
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
		default:
			err = write(newPath, actual)
			if failure == nil {
				failure = &Mismatch{Name: item.file, Path: path, NewPath: newPath, Missing: missing}
				if !missing {
					expected := string(stored)
					if item.json {
						if indented, indentErr := indentJSON(stored); indentErr == nil {
							expected = indented
						}
					}
					failure.Diff = lineDiff(expected, item.data)
				}
			}
		}
		if err != nil {
			return "", err
		}
	}
	if failure != nil {
		return "", failure
	}
	return outcome, nil
}

// AssertAccessibilitySnapshot fails the test with a line diff when the
// screen-reader text or the accessibility tree differs from the stored
// snapshot name (see CheckAccessibility).
func AssertAccessibilitySnapshot(t testing.TB, session *termite.Session, name string, options ...Options) {
	t.Helper()
	var chosen Options
	if len(options) > 0 {
		chosen = options[0]
	}
	if _, err := CheckAccessibility(session, name, chosen); err != nil {
		t.Fatal(err)
	}
}
