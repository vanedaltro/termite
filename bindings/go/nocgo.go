//go:build !cgo

// Package termite wraps the native Termite C library through cgo, so it
// needs cgo: build with CGO_ENABLED=1 and a C compiler, and point
// CGO_CFLAGS and CGO_LDFLAGS (or -tags termite_pkgconfig) at the library.
// See docs/go.md.
package termite

// This build has cgo disabled. The name below is undefined on purpose, so
// the compiler error names the fix.
var _ = termite_needs_cgo_set_CGO_ENABLED_1_and_install_a_C_compiler_see_docs_go_md
