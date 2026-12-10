package termite

import (
	"errors"
	"math"
	"strings"
	"testing"
	"time"
)

func TestStatusCodesHaveNamedConstants(t *testing.T) {
	codes := []struct {
		err  Error
		code int32
		name string
	}{
		{ErrInvalidArgument, 1, "invalid argument"}, {ErrInvalidHandle, 2, "invalid handle"},
		{ErrWrongThread, 3, "wrong thread"}, {ErrBufferTooSmall, 4, "buffer too small"},
		{ErrInvalidView, 5, "invalid view"}, {ErrTerminalError, 6, "terminal error"},
		{ErrPanic, 7, "panic"}, {ErrClosed, 8, "closed"}, {ErrInvalidUTF8, 9, "invalid UTF-8"},
		{ErrUnsupported, 10, "unsupported"}, {ErrQueueFull, 11, "queue full"},
	}
	for _, item := range codes {
		if int32(item.err) != item.code {
			t.Errorf("%v has code %d, want %d", item.err, int32(item.err), item.code)
		}
		if want := "Termite error " + itoa(item.code) + " (" + item.name + ")"; item.err.Error() != want {
			t.Errorf("Error() = %q, want %q", item.err.Error(), want)
		}
	}
	if got := Error(42).Error(); got != "Termite error 42" {
		t.Errorf("an unknown code reads %q", got)
	}
}

func itoa(value int32) string {
	if value < 10 {
		return string(rune('0' + value))
	}
	return string(rune('0'+value/10)) + string(rune('0'+value%10))
}

func TestErrorsCompareWithErrorsIs(t *testing.T) {
	session, err := OpenHeadless(10, 2)
	if err != nil {
		t.Fatal(err)
	}
	if err := session.Submit(nil); !errors.Is(err, ErrInvalidArgument) {
		t.Fatalf("an empty tree reported %v", err)
	}
	if err := session.Close(); err != nil {
		t.Fatal(err)
	}
	if err := session.Draw(); !errors.Is(err, ErrClosed) {
		t.Fatalf("a closed session reported %v", err)
	}
}

func TestErrorsCarryTheLibraryDetail(t *testing.T) {
	session, err := OpenHeadless(10, 2)
	if err != nil {
		t.Fatal(err)
	}
	defer session.Close()
	_, err = session.Runtime([]byte(`{"op":"submit","root":{"kind":"lable","key":1}}`))
	var detail *ErrorDetail
	if !errors.As(err, &detail) {
		t.Fatalf("a rejected request reported %T %v without a detail", err, err)
	}
	if !errors.Is(err, ErrInvalidArgument) || detail.Status != ErrInvalidArgument {
		t.Fatalf("the detail wraps %v", detail.Status)
	}
	var code Error
	if !errors.As(err, &code) || code != ErrInvalidArgument {
		t.Fatalf("errors.As found code %v", code)
	}
	if detail.Kind != "invalid_request" || detail.Op != "submit" || !strings.Contains(detail.Message, "lable") {
		t.Fatalf("detail %+v", *detail)
	}
	if want := "Termite error 1 (invalid argument) in submit: "; !strings.HasPrefix(err.Error(), want) {
		t.Fatalf("Error() = %q", err.Error())
	}
	_, err = session.Runtime([]byte(`{"op":"focus","key":404}`))
	if !errors.As(err, &detail) || detail.Kind != "invalid_focus" || detail.Op != "focus" {
		t.Fatalf("a runtime failure reported %v", err)
	}
	if err := session.Draw(); err != nil {
		t.Fatal(err)
	}

	_, err = OpenWithOptions([]byte(`{"version":1,"options":{"backend":"telepathy"}}`))
	if !errors.As(err, &detail) || detail.Op != "termite_open_with_options" ||
		detail.Kind != "invalid_request" || !strings.Contains(detail.Message, "telepathy") {
		t.Fatalf("a rejected open reported %v", err)
	}
}

func TestKindsAreTypedAndNamed(t *testing.T) {
	if Row.String() != "TERMITE_ROW" || Button.String() != "TERMITE_BUTTON" {
		t.Errorf("node kinds %v %v", Row, Button)
	}
	if Tab.String() != "TERMITE_TAB" || Pointer.String() != "TERMITE_POINTER" {
		t.Errorf("input kinds %v %v", Tab, Pointer)
	}
	if Idle.String() != "TERMITE_IDLE" || Targeted.String() != "TERMITE_TARGETED" {
		t.Errorf("event kinds %v %v", Idle, Targeted)
	}
	if got := EventKind(9).String(); got != "EventKind(9)" {
		t.Errorf("an unknown kind reads %q", got)
	}
}

func TestPollTimeoutRoundsUpToMilliseconds(t *testing.T) {
	cases := []struct {
		timeout time.Duration
		want    uint32
	}{
		{-time.Second, 0}, {0, 0}, {time.Nanosecond, 1}, {time.Millisecond, 1},
		{1500 * time.Microsecond, 2}, {250 * time.Millisecond, 250},
		{time.Duration(math.MaxInt64), math.MaxUint32},
	}
	for _, item := range cases {
		if got := pollMillis(item.timeout); got != item.want {
			t.Errorf("pollMillis(%v) = %d, want %d", item.timeout, got, item.want)
		}
	}
}

func TestPollWithZeroTimeoutReportsIdle(t *testing.T) {
	session, err := OpenHeadless(10, 2)
	if err != nil {
		t.Fatal(err)
	}
	defer session.Close()
	event, err := session.Poll(0)
	if err != nil || event.Kind != Idle {
		t.Fatalf("poll: %v %+v", err, event)
	}
}

func TestSnapshotAttributedWrapsTheExport(t *testing.T) {
	session, err := OpenHeadless(6, 1)
	if err != nil {
		t.Fatal(err)
	}
	defer session.Close()
	empty, err := session.SnapshotAttributed()
	if err != nil || len(empty) != 0 {
		t.Fatalf("before the first draw: %d bytes, %v", len(empty), err)
	}
	if err := session.Submit([]Node{{Key: 1, Kind: Label, Parent: Root, Text: "hi"}}); err != nil {
		t.Fatal(err)
	}
	if err := session.Draw(); err != nil {
		t.Fatal(err)
	}
	attributed, err := session.SnapshotAttributed()
	if err != nil {
		t.Fatal(err)
	}
	plain, err := session.Snapshot()
	if err != nil {
		t.Fatal(err)
	}
	if len(attributed) == 0 || string(attributed) == string(plain) {
		t.Fatalf("attributed snapshot of %d bytes, plain %d", len(attributed), len(plain))
	}
	// TMAS, version 1, then the little-endian frame size.
	if string(attributed[:4]) != "TMAS" || attributed[4] != 1 || attributed[6] != 6 || attributed[8] != 1 {
		t.Fatalf("attributed snapshot header % x", attributed[:10])
	}
}
