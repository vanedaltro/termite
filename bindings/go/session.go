// Package termite provides an owner-thread wrapper for the native Termite ABI.
package termite

/*
#cgo LDFLAGS: -ltermite_ffi
#include <stdlib.h>
#include "termite.h"
*/
import "C"

import (
	"fmt"
	"runtime"
	"sync"
	"unsafe"
)

const (
	Row       = C.TERMITE_ROW
	Column    = C.TERMITE_COLUMN
	Label     = C.TERMITE_LABEL
	Button    = C.TERMITE_BUTTON
	Root      = ^uint32(0)
	Tab       = C.TERMITE_TAB
	BackTab   = C.TERMITE_BACK_TAB
	Enter     = C.TERMITE_ENTER
	Resize    = C.TERMITE_RESIZE
	Pointer   = C.TERMITE_POINTER
	Escape    = C.TERMITE_ESCAPE
	Interrupt = C.TERMITE_INTERRUPT
	Idle      = C.TERMITE_IDLE
	Updated   = C.TERMITE_UPDATED
	Resized   = C.TERMITE_RESIZED
	Action    = C.TERMITE_ACTION
	Quit      = C.TERMITE_QUIT
	Targeted  = C.TERMITE_TARGETED
)

const CapabilityDashboardDocument = C.TERMITE_CAP_DASHBOARD_DOCUMENT
const CapabilityInteractionDocument = C.TERMITE_CAP_INTERACTION_DOCUMENT
const CapabilityContentDocument = C.TERMITE_CAP_CONTENT_DOCUMENT
const CapabilityTransportOptions = C.TERMITE_CAP_TRANSPORT_OPTIONS
const CapabilityPointerBoundaries = C.TERMITE_CAP_POINTER_BOUNDARIES
const CapabilityFocusEvents = C.TERMITE_CAP_FOCUS_EVENTS
const CapabilityScreenModes = C.TERMITE_CAP_SCREEN_MODES
const CapabilityHelpPanels = C.TERMITE_CAP_HELP_PANELS
const CapabilityMessageRouting = C.TERMITE_CAP_MESSAGE_ROUTING
const CapabilityReactiveState = C.TERMITE_CAP_REACTIVE_STATE
const CapabilityScrollRegions = C.TERMITE_CAP_SCROLL_REGIONS
const CapabilityScrollbars = C.TERMITE_CAP_SCROLLBARS
const CapabilityScrollbarInteraction = C.TERMITE_CAP_SCROLLBAR_INTERACTION
const CapabilityScrollbarStylesheet = C.TERMITE_CAP_SCROLLBAR_STYLESHEET
const CapabilityThemePalettes = C.TERMITE_CAP_THEME_PALETTES
const CapabilityBorderCaptions = C.TERMITE_CAP_BORDER_CAPTIONS
const CapabilityPointerShapes = C.TERMITE_CAP_POINTER_SHAPES
const CapabilityForceScroll = C.TERMITE_CAP_FORCE_SCROLL
const CapabilitySessionSubtitle = C.TERMITE_CAP_SESSION_SUBTITLE
const CapabilityTerminalSuspension = C.TERMITE_CAP_TERMINAL_SUSPENSION
const CapabilityOutputRouting = C.TERMITE_CAP_OUTPUT_ROUTING
const CapabilityTimerControl = C.TERMITE_CAP_TIMER_CONTROL
const CapabilityWorkerGroups = C.TERMITE_CAP_WORKER_GROUPS
const CapabilityWorkerProgress = C.TERMITE_CAP_WORKER_PROGRESS
const CapabilityTableLabels = C.TERMITE_CAP_TABLE_LABELS
const CapabilityStyledTableCells = C.TERMITE_CAP_STYLED_TABLE_CELLS
const CapabilityTableRowHeights = C.TERMITE_CAP_TABLE_ROW_HEIGHTS
const CapabilityTableRowStyles = C.TERMITE_CAP_TABLE_ROW_STYLES
const CapabilityTableSortAndWidths = C.TERMITE_CAP_TABLE_SORT_AND_WIDTHS
const CapabilityFieldValidators = C.TERMITE_CAP_FIELD_VALIDATORS
const CapabilityInputTemplates = C.TERMITE_CAP_INPUT_TEMPLATES
const CapabilityValidationEvents = C.TERMITE_CAP_VALIDATION_EVENTS
const CapabilityPatternValidators = C.TERMITE_CAP_PATTERN_VALIDATORS
const CapabilityHostValidators = C.TERMITE_CAP_HOST_VALIDATORS
const CapabilityLogOperations = C.TERMITE_CAP_LOG_OPERATIONS
const CapabilityLogWrap = C.TERMITE_CAP_LOG_WRAP
const CapabilityLogLineLimit = C.TERMITE_CAP_LOG_LINE_LIMIT
const CapabilityLogTextFormat = C.TERMITE_CAP_LOG_TEXT_FORMAT
const CapabilityLogReprHighlight = C.TERMITE_CAP_LOG_REPR_HIGHLIGHT
const CapabilityLogHighlightRules = C.TERMITE_CAP_LOG_HIGHLIGHT_RULES
const CapabilityLogRenderable = C.TERMITE_CAP_LOG_RENDERABLE
const CapabilityLogWriteScroll = C.TERMITE_CAP_LOG_WRITE_SCROLL
const CapabilityLogWidthOptions = C.TERMITE_CAP_LOG_WIDTH_OPTIONS
const CapabilityLogDeferredWrites = C.TERMITE_CAP_LOG_DEFERRED_WRITES
const CapabilityLogAnimatedScroll = C.TERMITE_CAP_LOG_ANIMATED_SCROLL
const CapabilityComponentQueries = C.TERMITE_CAP_COMPONENT_QUERIES
const CapabilityTimerMissedTicks = C.TERMITE_CAP_TIMER_MISSED_TICKS
const CapabilityTimerDiagnostics = C.TERMITE_CAP_TIMER_DIAGNOSTICS
const CapabilityWorkerStates = C.TERMITE_CAP_WORKER_STATES
const CapabilityReactiveRefresh = C.TERMITE_CAP_REACTIVE_REFRESH
const CapabilityTableCellGeometry = C.TERMITE_CAP_TABLE_CELL_GEOMETRY
const CapabilityTableCursorStyle = C.TERMITE_CAP_TABLE_CURSOR_STYLE
const CapabilityTableCursorMovement = C.TERMITE_CAP_TABLE_CURSOR_MOVEMENT
const CapabilityTableClickActivation = C.TERMITE_CAP_TABLE_CLICK_ACTIVATION
const CapabilityTableAnimatedReveal = C.TERMITE_CAP_TABLE_ANIMATED_REVEAL
const CapabilityAttributedSnapshot = C.TERMITE_CAP_ATTRIBUTED_SNAPSHOT
const CapabilityAttributedText = C.TERMITE_CAP_ATTRIBUTED_TEXT
const CapabilityTabStrip = C.TERMITE_CAP_TAB_STRIP
const CapabilityCalendarEvents = C.TERMITE_CAP_CALENDAR_EVENTS
const CapabilityCalendarPresentation = C.TERMITE_CAP_CALENDAR_PRESENTATION
const CapabilityLineGauge = C.TERMITE_CAP_LINE_GAUGE
const CapabilitySparklinePresentation = C.TERMITE_CAP_SPARKLINE_PRESENTATION
const CapabilityFooterActions = C.TERMITE_CAP_FOOTER_ACTIONS

// Capabilities reports the loaded library's supported document features.
func Capabilities() uint64 { return uint64(C.termite_capabilities()) }

// ABIVersion reports the loaded library version, with the major in the upper 16 bits.
func ABIVersion() uint32 { return uint32(C.termite_abi_version()) }

type Style struct {
	Foreground, Background uint32
	Bold                   bool
}

type Node struct {
	Key, Action  uint64
	Kind, Parent uint32
	Text         string
	Disabled     bool
	Style        *Style
}

type Event struct {
	Kind          uint32
	Action        uint64
	Columns, Rows uint16
}

type Error int32

func (status Error) Error() string { return fmt.Sprintf("Termite error %d", status) }

func check(status C.TermiteStatus) error {
	if status != C.TERMITE_OK {
		return Error(status)
	}
	return nil
}

type request struct {
	run  func(C.TermiteHandle) error
	done chan error
}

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

// OpenWithOptions opens a session using a versioned JSON options document.
func OpenWithOptions(document []byte) (*Session, error) {
	if Capabilities()&CapabilityTransportOptions == 0 {
		return nil, Error(C.TERMITE_UNSUPPORTED)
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
			opening <- Error(C.TERMITE_INVALID_ARGUMENT)
			return
		}
		var handle C.TermiteHandle
		err := check(open(&handle))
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
		return Error(C.TERMITE_CLOSED)
	}
	return session.send(run)
}

func (session *Session) send(run func(C.TermiteHandle) error) error {
	done := make(chan error)
	session.work <- request{run: run, done: done}
	return <-done
}

func (session *Session) Close() error {
	session.mutex.Lock()
	defer session.mutex.Unlock()
	if session.work == nil {
		return nil
	}
	err := session.send(func(handle C.TermiteHandle) error {
		return check(C.termite_close(handle))
	})
	close(session.work)
	session.work = nil
	return err
}

func (session *Session) Submit(nodes []Node) error {
	if len(nodes) == 0 || len(nodes) > 65536 {
		return Error(C.TERMITE_INVALID_ARGUMENT)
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
				return Error(C.TERMITE_INVALID_VIEW)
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
		return check(C.termite_submit(handle, &records[0], C.uint32_t(len(records))))
	})
}

func (session *Session) Inject(kind uint32, columns, rows uint16) error {
	return session.call(func(handle C.TermiteHandle) error {
		return check(C.termite_inject(handle, C.uint32_t(kind), C.uint16_t(columns), C.uint16_t(rows)))
	})
}

func (session *Session) Poll(timeoutMs uint32) (Event, error) {
	var event C.TermiteEvent
	err := session.call(func(handle C.TermiteHandle) error {
		return check(C.termite_poll(handle, C.uint32_t(timeoutMs), &event))
	})
	return Event{uint32(event.kind), uint64(event.action), uint16(event.columns), uint16(event.rows)}, err
}

func (session *Session) Draw() error {
	return session.call(func(handle C.TermiteHandle) error { return check(C.termite_draw(handle)) })
}

func (session *Session) Snapshot() ([]byte, error) {
	var bytes []byte
	err := session.call(func(handle C.TermiteHandle) error {
		var size C.size_t
		if err := check(C.termite_snapshot(handle, nil, 0, &size)); err != nil {
			return err
		}
		bytes = make([]byte, int(size))
		if len(bytes) == 0 {
			return nil
		}
		return check(C.termite_snapshot(handle, (*C.uint8_t)(&bytes[0]), size, &size))
	})
	return bytes, err
}

// RegisterSyntaxGrammar registers a trusted generated Tree-sitter entry point,
// such as C.tree_sitter_json, by name. Keep the grammar's code loaded until it
// is removed or the session closes.
func (session *Session) RegisterSyntaxGrammar(name string, language unsafe.Pointer) error {
	if name == "" || language == nil {
		return Error(C.TERMITE_INVALID_ARGUMENT)
	}
	bytes := []byte(name)
	return session.call(func(handle C.TermiteHandle) error {
		return check(C.termite_register_syntax_grammar(handle, (*C.uint8_t)(&bytes[0]),
			C.size_t(len(bytes)), C.TermiteSyntaxLanguage(language)))
	})
}

// Runtime executes a dashboard document and returns its JSON reply.
func (session *Session) Runtime(request []byte) ([]byte, error) {
	if len(request) == 0 {
		return nil, Error(C.TERMITE_INVALID_ARGUMENT)
	}
	var reply []byte
	err := session.call(func(handle C.TermiteHandle) error {
		if C.termite_capabilities()&C.TERMITE_CAP_DASHBOARD_DOCUMENT == 0 {
			return Error(C.TERMITE_INVALID_ARGUMENT)
		}
		if err := check(C.termite_runtime(handle, (*C.uint8_t)(&request[0]), C.size_t(len(request)))); err != nil {
			return err
		}
		var size C.size_t
		if err := check(C.termite_runtime_reply(handle, nil, 0, &size)); err != nil {
			return err
		}
		if size == 0 {
			return nil
		}
		reply = make([]byte, int(size))
		return check(C.termite_runtime_reply(handle, (*C.uint8_t)(&reply[0]), size, &size))
	})
	return reply, err
}
