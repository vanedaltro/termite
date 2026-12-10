package main

import (
	"fmt"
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

func run(session *termite.Session) error {
	var count int64
	if err := session.Submit(view(count)); err != nil {
		return err
	}
	for {
		if err := session.Draw(); err != nil {
			return err
		}
		event, err := session.Poll(250 * time.Millisecond)
		if err != nil || event.Kind == termite.Quit {
			return err
		}
		if event.Kind == termite.Action {
			count += map[uint64]int64{1: -1, 2: 1}[event.Action]
			if err := session.Submit(view(count)); err != nil {
				return err
			}
		}
	}
}

func main() {
	session, err := termite.OpenLive()
	if err == nil {
		err = run(session)
		if closeErr := session.Close(); err == nil {
			err = closeErr
		}
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
