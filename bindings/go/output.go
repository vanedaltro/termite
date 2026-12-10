//go:build cgo

package termite

import (
	"encoding/json"
	"errors"
	"unicode/utf8"
)

const outputRecordBytes = 16 * 1024

// ErrInvalidOutput reports a write that is not complete UTF-8 text.
var ErrInvalidOutput = errors.New("termite: output is not valid UTF-8")

// OutputWriter is an io.Writer that submits each Write as one record on a
// session output stream ("stdout" or "stderr"). Records reach the stream's
// route and its subscribers. Writes longer than 16 KiB are split on
// character boundaries. It may be used from any goroutine; a closed
// session reports its error.
type OutputWriter struct {
	session *Session
	stream  string
}

// NewOutputWriter returns a capture writer for one session output stream.
func NewOutputWriter(session *Session, stream string) *OutputWriter {
	return &OutputWriter{session: session, stream: stream}
}

// Write submits data as write_output records and reports how many bytes
// were submitted. Data that is not valid UTF-8 returns [ErrInvalidOutput].
func (writer *OutputWriter) Write(data []byte) (int, error) {
	if !utf8.Valid(data) {
		return 0, ErrInvalidOutput
	}
	written := 0
	for written < len(data) {
		end := len(data)
		if end-written > outputRecordBytes {
			end = written + outputRecordBytes
			for end > written && !utf8.RuneStart(data[end]) {
				end--
			}
		}
		request, err := json.Marshal(map[string]string{
			"op":     "write_output",
			"stream": writer.stream,
			"text":   string(data[written:end]),
		})
		if err != nil {
			return written, err
		}
		if _, err := writer.session.Runtime(request); err != nil {
			return written, err
		}
		written = end
	}
	return written, nil
}
