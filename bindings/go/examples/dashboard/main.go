package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"

	"github.com/vanedaltro/termite/bindings/go"
)

func compose(session *termite.Session) error {
	styled := termite.LabelNode(3, "TUI \"界\"", &termite.Style{Foreground: 2, Bold: true})
	table := termite.Scene{"kind": "table", "key": 4,
		"columns": []termite.Scene{{"key": 1, "header": "Value", "width": 8}},
		"rows":    []termite.Scene{termite.TableRow(10, map[uint64]string{1: "a\\b"})},
		"options": termite.Scene{"height": 2},
	}
	root := termite.ColumnNode(1, termite.RowNode(2, styled), table)
	data, err := json.Marshal(termite.Scene{"op": "submit", "root": root})
	if err != nil {
		return err
	}
	_, err = session.Runtime(data)
	return err
}

func replay() (result error) {
	var session *termite.Session
	var err error
	composing := len(os.Args) > 1 && os.Args[1] == "--compose"
	if len(os.Args) > 1 && !composing {
		session, err = termite.OpenWithOptions([]byte(os.Args[1]))
	} else {
		session, err = termite.Open(true, 18, 6)
	}
	if err != nil {
		return err
	}
	defer func() {
		if err := session.Close(); result == nil {
			result = err
		}
	}()
	if composing {
		if err := compose(session); err != nil {
			return err
		}
	}
	input := bufio.NewScanner(os.Stdin)
	input.Buffer(make([]byte, 4096), 1048577)
	for input.Scan() {
		reply, err := session.Runtime(input.Bytes())
		if err != nil {
			return err
		}
		if _, err := fmt.Println(string(reply)); err != nil {
			return err
		}
	}
	return input.Err()
}

func main() {
	if err := replay(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
