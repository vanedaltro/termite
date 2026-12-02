// Command syntax_grammar registers a separately built grammar module and
// replays runtime requests. The line protocol matches syntax_grammar.c.
package main

/*
#cgo linux LDFLAGS: -ldl
#include <dlfcn.h>
#include <stdlib.h>
*/
import "C"

import (
	"bufio"
	"errors"
	"fmt"
	"os"
	"strings"
	"unsafe"

	"github.com/vanedaltro/termite/bindings/go"
)

// load keeps the module loaded for the life of the process.
func load(path, symbol string) (unsafe.Pointer, error) {
	cPath, cSymbol := C.CString(path), C.CString(symbol)
	defer C.free(unsafe.Pointer(cPath))
	defer C.free(unsafe.Pointer(cSymbol))
	module := C.dlopen(cPath, C.RTLD_NOW|C.RTLD_LOCAL)
	if module == nil {
		return nil, errors.New(C.GoString(C.dlerror()))
	}
	entry := C.dlsym(module, cSymbol)
	if entry == nil {
		return nil, errors.New(C.GoString(C.dlerror()))
	}
	return entry, nil
}

func replay() (result error) {
	if len(os.Args) != 3 {
		return errors.New("usage: syntax_grammar <module> <entry symbol>")
	}
	entry, err := load(os.Args[1], os.Args[2])
	if err != nil {
		return err
	}
	session, err := termite.Open(true, 20, 2)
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
		line := input.Text()
		var reply string
		if name, found := strings.CutPrefix(line, "register "); found {
			err = session.RegisterSyntaxGrammar(name, entry)
			reply = `{"status":0}`
		} else {
			var bytes []byte
			bytes, err = session.Runtime([]byte(line))
			reply = string(bytes)
		}
		var status termite.Error
		if errors.As(err, &status) {
			reply = fmt.Sprintf(`{"status":%d}`, int32(status))
		} else if err != nil {
			return err
		}
		if _, err := fmt.Println(reply); err != nil {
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
