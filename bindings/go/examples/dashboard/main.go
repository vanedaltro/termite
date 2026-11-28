package main

import (
	"bufio"
	"fmt"
	"os"

	"github.com/vanedaltro/termite/bindings/go"
)

func replay() (result error) {
	var session *termite.Session
	var err error
	if len(os.Args) > 1 {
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
