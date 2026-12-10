package termite

/*
#include "termite.h"
*/
import "C"

import (
	"encoding/json"
	"time"
	"unsafe"
)

// Event-loop features reported by EventLoopFeatures (ABI 1.136).
const (
	LoopWake         = uint64(C.TERMITE_LOOP_WAKE)
	LoopPost         = uint64(C.TERMITE_LOOP_POST)
	LoopWaitFD       = uint64(C.TERMITE_LOOP_WAIT_FD)
	LoopWaitHandle   = uint64(C.TERMITE_LOOP_WAIT_HANDLE)
	LoopNextDeadline = uint64(C.TERMITE_LOOP_NEXT_DEADLINE)
)

// EventLoopFeatures reports the event-loop calls the loaded library supports.
func EventLoopFeatures() uint64 { return uint64(C.termite_event_loop_features()) }

// Waker wakes a session and posts messages to it. It is safe to use from
// any goroutine, including while another goroutine blocks in Poll.
type Waker struct {
	id C.TermiteWaker
}

// Waker enables cross-thread wakeups for the session and returns its waker.
// Once enabled, a blocking Poll returns early (Idle) when a goroutine wakes
// the session, posts a message or a worker finishes.
func (session *Session) Waker() (*Waker, error) {
	var id C.TermiteWaker
	err := session.call(func(handle C.TermiteHandle) error {
		return checkOn(handle, C.termite_waker(handle, &id))
	})
	if err != nil {
		return nil, err
	}
	return &Waker{id: id}, nil
}

// Wake interrupts a blocking poll and makes the wait handle ready.
func (waker *Waker) Wake() error { return check(C.termite_wake(waker.id)) }

// Post queues a tagged message with an optional UTF-8 payload (nil for none).
// Messages from one goroutine arrive in the order it posted them.
func (waker *Waker) Post(tag uint64, payload []byte) error {
	if payload == nil {
		return check(C.termite_post(waker.id, C.uint64_t(tag), nil, 0))
	}
	data := (*C.uint8_t)(unsafe.Pointer(unsafe.SliceData(payload)))
	return check(C.termite_post(waker.id, C.uint64_t(tag), data, C.size_t(len(payload))))
}

// Posted is a message read by PollPosted.
type Posted struct {
	Tag     uint64  `json:"tag"`
	Payload *string `json:"payload"`
}

// PollPosted reads the oldest posted message, or nil when none is queued.
func (session *Session) PollPosted() (*Posted, error) {
	reply, err := session.Runtime([]byte(`{"op":"poll_posted"}`))
	if err != nil {
		return nil, err
	}
	var posted *Posted
	if err := json.Unmarshal(reply, &posted); err != nil {
		return nil, err
	}
	return posted, nil
}

// WaitHandle returns the OS readiness handle: a file descriptor on Unix or
// an event HANDLE on Windows. After it becomes ready, call PollPosted,
// Poll(0) and the poll_runtime operation until each is idle. The session
// owns the handle; never close it.
func (session *Session) WaitHandle() (uintptr, error) {
	var raw C.intptr_t
	err := session.call(func(handle C.TermiteHandle) error {
		return checkOn(handle, C.termite_wait_handle(handle, &raw))
	})
	return uintptr(raw), err
}

// NextDeadline reports how long a loop may sleep before the session needs
// servicing. The boolean is false when no deadline is scheduled.
func (session *Session) NextDeadline() (time.Duration, bool, error) {
	var milliseconds C.int64_t
	err := session.call(func(handle C.TermiteHandle) error {
		return checkOn(handle, C.termite_next_deadline_ms(handle, &milliseconds))
	})
	if err != nil || milliseconds < 0 {
		return 0, false, err
	}
	return time.Duration(milliseconds) * time.Millisecond, true, nil
}
