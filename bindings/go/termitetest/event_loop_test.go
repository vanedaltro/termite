package termitetest

import (
	"fmt"
	"sync"
	"testing"
	"time"

	termite "github.com/vanedaltro/termite/bindings/go"
)

func TestGoroutinesWakeAndPostToABlockingPoll(t *testing.T) {
	if termite.EventLoopFeatures()&(termite.LoopWake|termite.LoopPost) == 0 {
		t.Fatal("the library lacks wake and post")
	}
	session, err := termite.Open(true, 10, 2)
	if err != nil {
		t.Fatal(err)
	}
	defer session.Close()
	waker, err := session.Waker()
	if err != nil {
		t.Fatal(err)
	}
	go func() {
		time.Sleep(50 * time.Millisecond)
		if err := waker.Wake(); err != nil {
			t.Error(err)
		}
	}()
	started := time.Now()
	event, err := session.Poll(30 * time.Second)
	if err != nil || event.Kind != termite.Idle {
		t.Fatalf("poll: %v %+v", err, event)
	}
	if elapsed := time.Since(started); elapsed > 10*time.Second {
		t.Fatalf("the wake took %v", elapsed)
	}

	const senders, messages = 4, 200
	var group sync.WaitGroup
	for sender := uint64(0); sender < senders; sender++ {
		group.Add(1)
		go func(sender uint64) {
			defer group.Done()
			for sequence := uint64(0); sequence < messages; sequence++ {
				payload := []byte(fmt.Sprintf(`{"n":%d}`, sequence))
				if err := waker.Post(sender<<32|sequence, payload); err != nil {
					t.Error(err)
					return
				}
			}
		}(sender)
	}
	group.Wait()
	next := make([]uint64, senders)
	for received := 0; received < senders*messages; received++ {
		posted, err := session.PollPosted()
		if err != nil || posted == nil {
			t.Fatalf("message %d: %v %v", received, posted, err)
		}
		sender, sequence := posted.Tag>>32, posted.Tag&0xFFFFFFFF
		if sequence != next[sender] || posted.Payload == nil || *posted.Payload != fmt.Sprintf(`{"n":%d}`, sequence) {
			t.Fatalf("sender %d: got %d %v, want %d", sender, sequence, posted.Payload, next[sender])
		}
		next[sender]++
	}
	if posted, err := session.PollPosted(); err != nil || posted != nil {
		t.Fatalf("extra message %v %v", posted, err)
	}
	if err := waker.Post(9, nil); err != nil {
		t.Fatal(err)
	}
	if deadline, ok, err := session.NextDeadline(); err != nil || !ok || deadline != 0 {
		t.Fatalf("deadline with a pending post: %v %v %v", deadline, ok, err)
	}
	if posted, err := session.PollPosted(); err != nil || posted == nil || posted.Payload != nil {
		t.Fatalf("payload-free post: %v %v", posted, err)
	}
	if _, ok, err := session.NextDeadline(); err != nil || ok {
		t.Fatalf("idle deadline: %v %v", ok, err)
	}
	if _, err := session.WaitHandle(); err != nil {
		t.Fatal(err)
	}
	if err := session.Close(); err != nil {
		t.Fatal(err)
	}
	if err := waker.Wake(); err == nil {
		t.Fatal("a waker must fail after close")
	}
}
