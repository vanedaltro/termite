// Package termite provides an owner-thread wrapper for the native Termite ABI.
package termite

/*
#cgo LDFLAGS: -ltermite_ffi
#include <stdlib.h>
#include "termite.h"
*/
import "C"

import (
	"encoding/json"
	"fmt"
	"math"
	"runtime"
	"sync"
	"time"
	"unsafe"
)

// NodeKind is the kind of a [Node]: Row, Column, Label or Button. The
// values are the C constants TERMITE_ROW and so on.
type NodeKind uint32

// Node kinds.
const (
	Row    = NodeKind(C.TERMITE_ROW)
	Column = NodeKind(C.TERMITE_COLUMN)
	Label  = NodeKind(C.TERMITE_LABEL)
	Button = NodeKind(C.TERMITE_BUTTON)
)

// Root is the Parent of the first node of a tree.
const Root = ^uint32(0)

// String returns the C name of the kind, such as "TERMITE_ROW".
func (kind NodeKind) String() string {
	return kindName("NodeKind", uint32(kind), []string{1: "TERMITE_ROW", 2: "TERMITE_COLUMN",
		3: "TERMITE_LABEL", 4: "TERMITE_BUTTON"})
}

// InputKind is an input for [Session.Inject]. The values are the C
// constants TERMITE_TAB and so on.
type InputKind uint32

// Input kinds.
const (
	Tab       = InputKind(C.TERMITE_TAB)
	BackTab   = InputKind(C.TERMITE_BACK_TAB)
	Enter     = InputKind(C.TERMITE_ENTER)
	Escape    = InputKind(C.TERMITE_ESCAPE)
	Interrupt = InputKind(C.TERMITE_INTERRUPT)
	Resize    = InputKind(C.TERMITE_RESIZE)
	Pointer   = InputKind(C.TERMITE_POINTER)
)

// String returns the C name of the kind, such as "TERMITE_TAB".
func (kind InputKind) String() string {
	return kindName("InputKind", uint32(kind), []string{1: "TERMITE_TAB", 2: "TERMITE_BACK_TAB",
		3: "TERMITE_ENTER", 4: "TERMITE_ESCAPE", 5: "TERMITE_INTERRUPT", 6: "TERMITE_RESIZE",
		7: "TERMITE_POINTER"})
}

// EventKind is the kind of an [Event]. The values are the C constants
// TERMITE_IDLE and so on.
type EventKind uint32

// Event kinds.
const (
	Idle     = EventKind(C.TERMITE_IDLE)
	Updated  = EventKind(C.TERMITE_UPDATED)
	Resized  = EventKind(C.TERMITE_RESIZED)
	Action   = EventKind(C.TERMITE_ACTION)
	Quit     = EventKind(C.TERMITE_QUIT)
	Targeted = EventKind(C.TERMITE_TARGETED)
)

// String returns the C name of the kind, such as "TERMITE_IDLE".
func (kind EventKind) String() string {
	return kindName("EventKind", uint32(kind), []string{0: "TERMITE_IDLE", 1: "TERMITE_UPDATED",
		2: "TERMITE_RESIZED", 3: "TERMITE_ACTION", 4: "TERMITE_QUIT", 5: "TERMITE_TARGETED"})
}

func kindName(typeName string, value uint32, names []string) string {
	if int64(value) < int64(len(names)) && names[value] != "" {
		return names[value]
	}
	return fmt.Sprintf("%s(%d)", typeName, value)
}

// Capability bits reported by [Capabilities], one per ABI 1 feature. Each
// matches the C macro TERMITE_CAP_* of the same name; test a bit before
// using its feature, so an older library is detected.
const (
	CapabilityDashboardDocument     = C.TERMITE_CAP_DASHBOARD_DOCUMENT
	CapabilityInteractionDocument   = C.TERMITE_CAP_INTERACTION_DOCUMENT
	CapabilityContentDocument       = C.TERMITE_CAP_CONTENT_DOCUMENT
	CapabilityTransportOptions      = C.TERMITE_CAP_TRANSPORT_OPTIONS
	CapabilityPointerBoundaries     = C.TERMITE_CAP_POINTER_BOUNDARIES
	CapabilityFocusEvents           = C.TERMITE_CAP_FOCUS_EVENTS
	CapabilityScreenModes           = C.TERMITE_CAP_SCREEN_MODES
	CapabilityHelpPanels            = C.TERMITE_CAP_HELP_PANELS
	CapabilityMessageRouting        = C.TERMITE_CAP_MESSAGE_ROUTING
	CapabilityReactiveState         = C.TERMITE_CAP_REACTIVE_STATE
	CapabilityScrollRegions         = C.TERMITE_CAP_SCROLL_REGIONS
	CapabilityScrollbars            = C.TERMITE_CAP_SCROLLBARS
	CapabilityScrollbarInteraction  = C.TERMITE_CAP_SCROLLBAR_INTERACTION
	CapabilityScrollbarStylesheet   = C.TERMITE_CAP_SCROLLBAR_STYLESHEET
	CapabilityThemePalettes         = C.TERMITE_CAP_THEME_PALETTES
	CapabilityBorderCaptions        = C.TERMITE_CAP_BORDER_CAPTIONS
	CapabilityPointerShapes         = C.TERMITE_CAP_POINTER_SHAPES
	CapabilityForceScroll           = C.TERMITE_CAP_FORCE_SCROLL
	CapabilitySessionSubtitle       = C.TERMITE_CAP_SESSION_SUBTITLE
	CapabilityTerminalSuspension    = C.TERMITE_CAP_TERMINAL_SUSPENSION
	CapabilityOutputRouting         = C.TERMITE_CAP_OUTPUT_ROUTING
	CapabilityTimerControl          = C.TERMITE_CAP_TIMER_CONTROL
	CapabilityWorkerGroups          = C.TERMITE_CAP_WORKER_GROUPS
	CapabilityWorkerProgress        = C.TERMITE_CAP_WORKER_PROGRESS
	CapabilityTableLabels           = C.TERMITE_CAP_TABLE_LABELS
	CapabilityStyledTableCells      = C.TERMITE_CAP_STYLED_TABLE_CELLS
	CapabilityTableRowHeights       = C.TERMITE_CAP_TABLE_ROW_HEIGHTS
	CapabilityTableRowStyles        = C.TERMITE_CAP_TABLE_ROW_STYLES
	CapabilityTableSortAndWidths    = C.TERMITE_CAP_TABLE_SORT_AND_WIDTHS
	CapabilityFieldValidators       = C.TERMITE_CAP_FIELD_VALIDATORS
	CapabilityInputTemplates        = C.TERMITE_CAP_INPUT_TEMPLATES
	CapabilityValidationEvents      = C.TERMITE_CAP_VALIDATION_EVENTS
	CapabilityPatternValidators     = C.TERMITE_CAP_PATTERN_VALIDATORS
	CapabilityHostValidators        = C.TERMITE_CAP_HOST_VALIDATORS
	CapabilityLogOperations         = C.TERMITE_CAP_LOG_OPERATIONS
	CapabilityLogWrap               = C.TERMITE_CAP_LOG_WRAP
	CapabilityLogLineLimit          = C.TERMITE_CAP_LOG_LINE_LIMIT
	CapabilityLogTextFormat         = C.TERMITE_CAP_LOG_TEXT_FORMAT
	CapabilityLogReprHighlight      = C.TERMITE_CAP_LOG_REPR_HIGHLIGHT
	CapabilityLogHighlightRules     = C.TERMITE_CAP_LOG_HIGHLIGHT_RULES
	CapabilityLogRenderable         = C.TERMITE_CAP_LOG_RENDERABLE
	CapabilityLogWriteScroll        = C.TERMITE_CAP_LOG_WRITE_SCROLL
	CapabilityLogWidthOptions       = C.TERMITE_CAP_LOG_WIDTH_OPTIONS
	CapabilityLogDeferredWrites     = C.TERMITE_CAP_LOG_DEFERRED_WRITES
	CapabilityLogAnimatedScroll     = C.TERMITE_CAP_LOG_ANIMATED_SCROLL
	CapabilityComponentQueries      = C.TERMITE_CAP_COMPONENT_QUERIES
	CapabilityTimerMissedTicks      = C.TERMITE_CAP_TIMER_MISSED_TICKS
	CapabilityTimerDiagnostics      = C.TERMITE_CAP_TIMER_DIAGNOSTICS
	CapabilityWorkerStates          = C.TERMITE_CAP_WORKER_STATES
	CapabilityReactiveRefresh       = C.TERMITE_CAP_REACTIVE_REFRESH
	CapabilityTableCellGeometry     = C.TERMITE_CAP_TABLE_CELL_GEOMETRY
	CapabilityTableCursorStyle      = C.TERMITE_CAP_TABLE_CURSOR_STYLE
	CapabilityTableCursorMovement   = C.TERMITE_CAP_TABLE_CURSOR_MOVEMENT
	CapabilityTableClickActivation  = C.TERMITE_CAP_TABLE_CLICK_ACTIVATION
	CapabilityTableAnimatedReveal   = C.TERMITE_CAP_TABLE_ANIMATED_REVEAL
	CapabilityAttributedSnapshot    = C.TERMITE_CAP_ATTRIBUTED_SNAPSHOT
	CapabilityAttributedText        = C.TERMITE_CAP_ATTRIBUTED_TEXT
	CapabilityTabStrip              = C.TERMITE_CAP_TAB_STRIP
	CapabilityCalendarEvents        = C.TERMITE_CAP_CALENDAR_EVENTS
	CapabilityCalendarPresentation  = C.TERMITE_CAP_CALENDAR_PRESENTATION
	CapabilityLineGauge             = C.TERMITE_CAP_LINE_GAUGE
	CapabilitySparklinePresentation = C.TERMITE_CAP_SPARKLINE_PRESENTATION
	CapabilityFooterActions         = C.TERMITE_CAP_FOOTER_ACTIONS
)

// Capabilities reports the loaded library's supported document features.
func Capabilities() uint64 { return uint64(C.termite_capabilities()) }

// ABIVersion reports the loaded library version, with the major in the upper 16 bits.
func ABIVersion() uint32 { return uint32(C.termite_abi_version()) }

// Style colors a node: Foreground and Background are color codes (0 default,
// 1 bright white (ANSI 15), 2 bright cyan (ANSI 14), 0x100|index for the
// 256-color palette, 0x01RRGGBB).
type Style struct {
	Foreground, Background uint32
	Bold                   bool
}

// Node is one node of a tree for [Session.Submit]. Key is unique in the
// tree; Action is what a Button reports when activated; Kind is Row,
// Column, Label or Button; Parent is the index of an earlier Row or Column,
// or Root for the first node. A non-nil Style styles the node.
type Node struct {
	Key, Action uint64
	Kind        NodeKind
	Parent      uint32
	Text        string
	Disabled    bool
	Style       *Style
}

// Event is what [Session.Poll] reports: Kind is Idle, Updated, Resized,
// Action, Quit or Targeted; Action holds the reported action or targeted
// key; Columns and Rows hold the size after a resize.
type Event struct {
	Kind          EventKind
	Action        uint64
	Columns, Rows uint16
}

// Error is a status code from the C ABI other than TERMITE_OK. Every code
// has a named constant, so callers compare with errors.Is:
//
//	if errors.Is(err, termite.ErrUnsupported) { ... }
//
// A code added in ABI 1.N is returned only by calls added in 1.N or later;
// treat any other nonzero code as a failure. The text of Error() is not
// part of the compatibility promise; compare codes, not messages. When the
// library explains a failure (ABI 1.150), the call returns an *ErrorDetail,
// which wraps the Error.
type Error int32

// The status codes of the C ABI, under their C names without the
// TERMITE_ prefix.
const (
	// ErrInvalidArgument (TERMITE_INVALID_ARGUMENT) rejects a malformed
	// request or argument.
	ErrInvalidArgument = Error(C.TERMITE_INVALID_ARGUMENT)
	// ErrInvalidHandle (TERMITE_INVALID_HANDLE) names no open session.
	ErrInvalidHandle = Error(C.TERMITE_INVALID_HANDLE)
	// ErrWrongThread (TERMITE_WRONG_THREAD) is a call from a thread that
	// does not own the session.
	ErrWrongThread = Error(C.TERMITE_WRONG_THREAD)
	// ErrBufferTooSmall (TERMITE_BUFFER_TOO_SMALL) is an output buffer
	// smaller than the reply.
	ErrBufferTooSmall = Error(C.TERMITE_BUFFER_TOO_SMALL)
	// ErrInvalidView (TERMITE_INVALID_VIEW) is a malformed node tree.
	ErrInvalidView = Error(C.TERMITE_INVALID_VIEW)
	// ErrTerminalError (TERMITE_TERMINAL_ERROR) is a terminal I/O failure.
	ErrTerminalError = Error(C.TERMITE_TERMINAL_ERROR)
	// ErrPanic (TERMITE_PANIC) reports a caught panic; the session then
	// only accepts Close.
	ErrPanic = Error(C.TERMITE_PANIC)
	// ErrClosed (TERMITE_CLOSED) is a call on a closed session.
	ErrClosed = Error(C.TERMITE_CLOSED)
	// ErrInvalidUTF8 (TERMITE_INVALID_UTF8) is text that is not UTF-8.
	ErrInvalidUTF8 = Error(C.TERMITE_INVALID_UTF8)
	// ErrUnsupported (TERMITE_UNSUPPORTED) is a feature the loaded library
	// lacks, or a library whose ABI major is not 1.
	ErrUnsupported = Error(C.TERMITE_UNSUPPORTED)
	// ErrQueueFull (TERMITE_QUEUE_FULL, ABI 1.136) is a post to a full
	// message queue.
	ErrQueueFull = Error(C.TERMITE_QUEUE_FULL)
)

var statusNames = []string{1: "invalid argument", 2: "invalid handle", 3: "wrong thread",
	4: "buffer too small", 5: "invalid view", 6: "terminal error", 7: "panic", 8: "closed",
	9: "invalid UTF-8", 10: "unsupported", 11: "queue full"}

// Error names the status code, such as "Termite error 3 (wrong thread)".
func (status Error) Error() string {
	if status > 0 && int(status) < len(statusNames) {
		return fmt.Sprintf("Termite error %d (%s)", int32(status), statusNames[status])
	}
	return fmt.Sprintf("Termite error %d", int32(status))
}

// ErrorDetail is a failed call that the library explained (ABI 1.150,
// termite_last_error). It wraps the status code, so errors.Is(err,
// ErrInvalidArgument) and errors.As with a termite.Error still work:
//
//	var detail *termite.ErrorDetail
//	if errors.As(err, &detail) { log.Print(detail.Kind, detail.Message) }
//
// Status, Kind and Op are stable; the Message text is not part of the
// compatibility promise.
type ErrorDetail struct {
	// Status is the code the call returned.
	Status Error `json:"status"`
	// Kind names the cause, such as "invalid_request" or "invalid_view";
	// docs/dashboard-protocol.md lists the kinds.
	Kind string `json:"kind"`
	// Op is the failed document operation, or the C function, such as
	// "termite_draw".
	Op string `json:"op"`
	// Message describes the failure.
	Message string `json:"message"`
}

// Error reads like "Termite error 1 (invalid argument) in submit: ...".
func (detail *ErrorDetail) Error() string {
	text := detail.Status.Error()
	if detail.Op != "" {
		text += " in " + detail.Op
	}
	if detail.Message != "" {
		text += ": " + detail.Message
	}
	return text
}

// Unwrap returns the status code.
func (detail *ErrorDetail) Unwrap() error { return detail.Status }

func check(status C.TermiteStatus) error {
	if status != C.TERMITE_OK {
		return Error(status)
	}
	return nil
}

// checkOn is check with the library's detail of the failure: the last call
// on the session handle, or this thread's last open or close for handle 0.
// Call it on the thread that made the call.
func checkOn(handle C.TermiteHandle, status C.TermiteStatus) error {
	if status == C.TERMITE_OK {
		return nil
	}
	if detail := lastError(handle); detail != nil && detail.Status == Error(status) {
		return detail
	}
	return Error(status)
}

// lastError reads termite_last_error, or returns nil when there is no detail.
func lastError(handle C.TermiteHandle) *ErrorDetail {
	if C.termite_abi_version()&0xFFFF < 150 {
		return nil
	}
	var size C.size_t
	if C.termite_last_error(handle, nil, 0, &size) != C.TERMITE_OK || size == 0 {
		return nil
	}
	bytes := make([]byte, int(size))
	if C.termite_last_error(handle, (*C.uint8_t)(&bytes[0]), size, &size) != C.TERMITE_OK {
		return nil
	}
	var detail ErrorDetail
	if json.Unmarshal(bytes, &detail) != nil {
		return nil
	}
	return &detail
}

type request struct {
	run  func(C.TermiteHandle) error
	done chan error
}

// Session is an open Termite session. Its calls run on the dedicated OS
// thread that opened it, so any goroutine may use it; after Close they
// report TERMITE_CLOSED.
type Session struct {
	mutex sync.Mutex
	work  chan request
}

// Open starts a dedicated OS thread. Call Close to release the session and thread.
func Open(headless bool, columns, rows uint16) (*Session, error) {
	var mode C.uint32_t
	if headless {
		mode = 1
	}
	return openOnOwner(func(handle *C.TermiteHandle) C.TermiteStatus {
		return C.termite_open(mode, C.uint16_t(columns), C.uint16_t(rows), handle)
	})
}

// OpenHeadless opens an in-memory session of columns x rows without a
// terminal; it is Open(true, columns, rows).
func OpenHeadless(columns, rows uint16) (*Session, error) { return Open(true, columns, rows) }

// OpenLive opens a full-screen session on the terminal, which sets the
// size; it is Open(false, 0, 0).
func OpenLive() (*Session, error) { return Open(false, 0, 0) }

// OpenWithOptions opens a session using a versioned JSON options document.
func OpenWithOptions(document []byte) (*Session, error) {
	if Capabilities()&CapabilityTransportOptions == 0 {
		return nil, ErrUnsupported
	}
	return openOnOwner(func(handle *C.TermiteHandle) C.TermiteStatus {
		data := (*C.uint8_t)(unsafe.Pointer(unsafe.SliceData(document)))
		return C.termite_open_with_options(data, C.size_t(len(document)), handle)
	})
}

func openOnOwner(open func(*C.TermiteHandle) C.TermiteStatus) (*Session, error) {
	opening := make(chan error, 1)
	session := &Session{work: make(chan request)}
	go func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		if C.termite_abi_version()>>16 != 1 {
			opening <- ErrUnsupported
			return
		}
		var handle C.TermiteHandle
		// A failed open leaves no handle; its detail is the thread's.
		err := checkOn(0, open(&handle))
		opening <- err
		if err != nil {
			return
		}
		for request := range session.work {
			request.done <- request.run(handle)
		}
	}()
	if err := <-opening; err != nil {
		return nil, err
	}
	return session, nil
}

func (session *Session) call(run func(C.TermiteHandle) error) error {
	session.mutex.Lock()
	defer session.mutex.Unlock()
	if session.work == nil {
		return ErrClosed
	}
	return session.send(run)
}

func (session *Session) send(run func(C.TermiteHandle) error) error {
	done := make(chan error)
	session.work <- request{run: run, done: done}
	return <-done
}

// Close closes the session, gives the terminal back and ends the session's
// thread. Closing a closed session does nothing.
func (session *Session) Close() error {
	session.mutex.Lock()
	defer session.mutex.Unlock()
	if session.work == nil {
		return nil
	}
	err := session.send(func(handle C.TermiteHandle) error {
		// Close releases the handle even when it fails.
		return checkOn(0, C.termite_close(handle))
	})
	close(session.work)
	session.work = nil
	return err
}

// Submit replaces the view with a tree of 1 to 65,536 nodes in parent
// order, whose texts total at most 1 MiB.
//
// Legacy (ABI 1.0), frozen but supported: prefer Runtime with the submit
// operation.
func (session *Session) Submit(nodes []Node) error {
	if len(nodes) == 0 || len(nodes) > 65536 {
		return ErrInvalidArgument
	}
	return session.call(func(handle C.TermiteHandle) error {
		records := make([]C.TermiteNode, len(nodes))
		defer func() {
			for _, record := range records {
				C.free(unsafe.Pointer(record.text))
			}
		}()
		totalText := 0
		for index, node := range nodes {
			if len(node.Text) > 1048576-totalText {
				return ErrInvalidView
			}
			totalText += len(node.Text)
			record := &records[index]
			record.key, record.action = C.uint64_t(node.Key), C.uint64_t(node.Action)
			record.kind, record.parent = C.uint32_t(node.Kind), C.uint32_t(node.Parent)
			if node.Text != "" {
				record.text = (*C.uint8_t)(C.CBytes([]byte(node.Text)))
				record.text_length = C.uint32_t(len(node.Text))
			}
			if node.Disabled {
				record.flags |= C.TERMITE_DISABLED
			}
			if node.Style != nil {
				record.flags |= C.TERMITE_STYLED
				record.style.foreground = C.uint32_t(node.Style.Foreground)
				record.style.background = C.uint32_t(node.Style.Background)
				if node.Style.Bold {
					record.style.bold = 1
				}
			}
		}
		return checkOn(handle, C.termite_submit(handle, &records[0], C.uint32_t(len(records))))
	})
}

// Inject handles one input (Tab, BackTab, Enter, Escape, Interrupt, Resize
// or Pointer) as if the terminal had sent it. Resize takes the new size and
// Pointer the clicked cell. Read the outcome with Poll.
//
// Legacy (ABI 1.0), frozen but supported: prefer the inject_interaction
// operation.
func (session *Session) Inject(kind InputKind, columns, rows uint16) error {
	return session.call(func(handle C.TermiteHandle) error {
		return checkOn(handle, C.termite_inject(handle, C.uint32_t(kind), C.uint16_t(columns), C.uint16_t(rows)))
	})
}

// Poll waits up to timeout for the next input and handles it. With nothing
// to handle it reports an Idle event. The wait is rounded up to whole
// milliseconds; zero or a negative timeout does not wait.
//
// Legacy (ABI 1.0), frozen but supported: prefer the poll_interaction
// operation with pointer_boundaries set.
func (session *Session) Poll(timeout time.Duration) (Event, error) {
	var event C.TermiteEvent
	milliseconds := pollMillis(timeout)
	err := session.call(func(handle C.TermiteHandle) error {
		return checkOn(handle, C.termite_poll(handle, C.uint32_t(milliseconds), &event))
	})
	return Event{EventKind(event.kind), uint64(event.action), uint16(event.columns), uint16(event.rows)}, err
}

// pollMillis converts a poll timeout to the C ABI's whole milliseconds,
// rounding up so a short positive wait still waits.
func pollMillis(timeout time.Duration) uint32 {
	if timeout <= 0 {
		return 0
	}
	milliseconds := timeout / time.Millisecond
	if timeout%time.Millisecond != 0 {
		milliseconds++
	}
	if milliseconds > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(milliseconds)
}

// Draw lays out and paints the submitted tree and keeps the frame for
// Snapshot.
func (session *Session) Draw() error {
	return session.call(func(handle C.TermiteHandle) error { return checkOn(handle, C.termite_draw(handle)) })
}

// Snapshot returns the last drawn frame in the termite_snapshot encoding
// (see termite.h); it is empty before the first Draw.
//
// Legacy (ABI 1.0), frozen but supported: prefer the attributed snapshot or
// the snapshot_text operation.
func (session *Session) Snapshot() ([]byte, error) {
	var bytes []byte
	err := session.call(func(handle C.TermiteHandle) error {
		var size C.size_t
		if err := checkOn(handle, C.termite_snapshot(handle, nil, 0, &size)); err != nil {
			return err
		}
		bytes = make([]byte, int(size))
		if len(bytes) == 0 {
			return nil
		}
		return checkOn(handle, C.termite_snapshot(handle, (*C.uint8_t)(&bytes[0]), size, &size))
	})
	return bytes, err
}

// SnapshotAttributed returns the last drawn frame with text attributes, in
// the attributed snapshot format of docs/transport-protocol.md (ABI 1.56).
// It is empty before the first Draw, and reports ErrUnsupported when the
// library lacks CapabilityAttributedSnapshot.
func (session *Session) SnapshotAttributed() ([]byte, error) {
	if Capabilities()&CapabilityAttributedSnapshot == 0 {
		return nil, ErrUnsupported
	}
	var bytes []byte
	err := session.call(func(handle C.TermiteHandle) error {
		var size C.size_t
		if err := checkOn(handle, C.termite_snapshot_attributed(handle, nil, 0, &size)); err != nil {
			return err
		}
		bytes = make([]byte, int(size))
		if len(bytes) == 0 {
			return nil
		}
		return checkOn(handle, C.termite_snapshot_attributed(handle, (*C.uint8_t)(&bytes[0]), size, &size))
	})
	return bytes, err
}

// RegisterSyntaxGrammar registers a trusted generated Tree-sitter entry point,
// such as C.tree_sitter_json, by name. Keep the grammar's code loaded until it
// is removed or the session closes.
func (session *Session) RegisterSyntaxGrammar(name string, language unsafe.Pointer) error {
	if name == "" || language == nil {
		return ErrInvalidArgument
	}
	bytes := []byte(name)
	return session.call(func(handle C.TermiteHandle) error {
		return checkOn(handle, C.termite_register_syntax_grammar(handle, (*C.uint8_t)(&bytes[0]),
			C.size_t(len(bytes)), C.TermiteSyntaxLanguage(language)))
	})
}

// Runtime executes a dashboard document and returns its JSON reply.
func (session *Session) Runtime(request []byte) ([]byte, error) {
	if len(request) == 0 {
		return nil, ErrInvalidArgument
	}
	var reply []byte
	err := session.call(func(handle C.TermiteHandle) error {
		if C.termite_capabilities()&C.TERMITE_CAP_DASHBOARD_DOCUMENT == 0 {
			return ErrUnsupported
		}
		if err := checkOn(handle, C.termite_runtime(handle, (*C.uint8_t)(&request[0]), C.size_t(len(request)))); err != nil {
			return err
		}
		var size C.size_t
		if err := checkOn(handle, C.termite_runtime_reply(handle, nil, 0, &size)); err != nil {
			return err
		}
		if size == 0 {
			return nil
		}
		reply = make([]byte, int(size))
		return checkOn(handle, C.termite_runtime_reply(handle, (*C.uint8_t)(&reply[0]), size, &size))
	})
	return reply, err
}
