package termitetest

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	termite "github.com/vanedaltro/termite/bindings/go"
)

// greeting opens the same scene as the Rust and Python snapshot tests.
func greeting(t *testing.T, text string) *termite.Session {
	t.Helper()
	session, err := termite.Open(true, 8, 3)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { session.Close() })
	request := `{"op":"submit","root":{"kind":"column","key":1,"children":[` +
		`{"kind":"label","key":2,"text":"Hi","style":{"foreground":23587008,"background":0,"bold":true}},` +
		`{"kind":"label","key":3,"text":"` + text + `"}]}}`
	if _, err := session.Runtime([]byte(request)); err != nil {
		t.Fatal(err)
	}
	return session
}

func TestSnapshotsAreByteIdenticalToRust(t *testing.T) {
	rust := filepath.Join("..", "..", "..", "crates", "termite", "tests", "snapshots")
	AssertSnapshot(t, greeting(t, "there"), "snapshot_testing_greeting", Options{Dir: rust, Update: Never})
}

func TestMismatchMissingAndUpdate(t *testing.T) {
	dir := t.TempDir()
	if _, err := Check(greeting(t, "there"), "greeting", Options{Dir: dir, Update: Never}); err == nil ||
		!err.(*Mismatch).Missing {
		t.Fatalf("expected a missing snapshot, got %v", err)
	}
	if outcome, err := Check(greeting(t, "there"), "greeting", Options{Dir: dir, Update: New}); outcome != "created" || err != nil {
		t.Fatal(outcome, err)
	}
	_, err := Check(greeting(t, "thete"), "greeting", Options{Dir: dir, Update: New})
	var mismatch *Mismatch
	if !errors.As(err, &mismatch) || mismatch.DifferingCells != 1 {
		t.Fatalf("expected a one-cell mismatch, got %v", err)
	}
	want := "1 cell differs in 1 row\n@@ row 1 @@\n- |there   |\n+ |thete   |\n      ^\n"
	if mismatch.Diff != want {
		t.Fatalf("diff %q", mismatch.Diff)
	}
	report, _ := os.ReadFile(mismatch.ReportPath)
	if strings.Count(string(report), `class="d"`) != 2 {
		t.Fatalf("report %s", report)
	}
	if _, err := os.Stat(mismatch.NewPath); err != nil {
		t.Fatal(err)
	}
	if outcome, err := Check(greeting(t, "thete"), "greeting", Options{Dir: dir, Update: Always}); outcome != "updated" || err != nil {
		t.Fatal(outcome, err)
	}
	entries, _ := os.ReadDir(dir)
	if len(entries) != 1 || entries[0].Name() != "greeting.snap" {
		t.Fatalf("entries %v", entries)
	}
}

func TestUpdateMode(t *testing.T) {
	for _, item := range []struct{ update, ci, mode string }{
		{"", "", New}, {"auto", "", New}, {"", "true", Never}, {"", "false", New},
		{"1", "true", Always}, {"new", "true", New}, {"never", "", Never},
	} {
		if got := updateMode(item.update, item.ci); got != item.mode {
			t.Errorf("%q %q: %s", item.update, item.ci, got)
		}
	}
}
