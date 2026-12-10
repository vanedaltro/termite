package main

import (
	"fmt"
	"math"
	"os"
	"time"

	"github.com/vanedaltro/termite/bindings/go"
)

func view(count int64) []termite.Node {
	return []termite.Node{
		{Key: 1, Kind: termite.Column, Parent: termite.Root},
		{Key: 2, Kind: termite.Label, Parent: 0, Text: fmt.Sprintf("Count: %d", count)},
		{Key: 3, Kind: termite.Row, Parent: 0},
		{Key: 4, Kind: termite.Button, Parent: 2, Text: "[-]", Action: 1},
		{Key: 5, Kind: termite.Button, Parent: 2, Text: "[+]", Action: 2},
	}
}

func run(headless bool) (result error) {
	session, err := termite.Open(headless, 16, 3)
	if err != nil {
		return err
	}
	defer func() {
		if err := session.Close(); result == nil {
			result = err
		}
	}()
	replay := []termite.InputKind{termite.Tab, termite.Enter, termite.Resize, termite.BackTab,
		termite.Enter, termite.BackTab, termite.Escape}
	var count int64
	if err := session.Submit(view(count)); err != nil {
		return err
	}
	for next := 0; ; {
		if err := session.Draw(); err != nil {
			return err
		}
		timeout := 250 * time.Millisecond
		if headless {
			frame, err := session.Snapshot()
			if err != nil {
				return err
			}
			fmt.Printf("%x\n", frame)
			if next >= len(replay) {
				return fmt.Errorf("replay exhausted before quit")
			}
			if err := session.Inject(replay[next], 12, 3); err != nil {
				return err
			}
			next++
			timeout = 0
		}
		event, err := session.Poll(timeout)
		for !headless && err == nil && event.Kind == termite.Idle {
			event, err = session.Poll(timeout)
		}
		if err != nil {
			return err
		}
		if headless {
			fmt.Printf("event %d %d\n", event.Kind, event.Action)
		}
		if event.Kind == termite.Quit {
			return nil
		}
		if event.Kind == termite.Action {
			if event.Action == 1 && count > math.MinInt64 {
				count--
			}
			if event.Action == 2 && count < math.MaxInt64 {
				count++
			}
			if err := session.Submit(view(count)); err != nil {
				return err
			}
		}
	}
}

func main() {
	headless := len(os.Args) == 2 && os.Args[1] == "--headless"
	if err := run(headless); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
