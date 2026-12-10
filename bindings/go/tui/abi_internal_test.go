package tui

import (
	"errors"
	"testing"

	termite "github.com/vanedaltro/termite/bindings/go"
)

func TestCheckABIRejectsOldOrForeignLibraries(t *testing.T) {
	if err := checkABI(1<<16 | MinABIMinor); err != nil {
		t.Fatalf("ABI 1.%d: %v", MinABIMinor, err)
	}
	if err := checkABI(1<<16 | (MinABIMinor + 5)); err != nil {
		t.Fatalf("a newer minor: %v", err)
	}
	for _, version := range []uint32{1<<16 | (MinABIMinor - 1), 2<<16 | 200, 0} {
		err := checkABI(version)
		var mismatch *ABIMismatchError
		if !errors.As(err, &mismatch) || mismatch.Major != version>>16 || mismatch.Minor != version&0xFFFF {
			t.Fatalf("version %#x reported %v", version, err)
		}
		if !errors.Is(err, termite.ErrUnsupported) {
			t.Fatalf("an ABI mismatch must be termite.ErrUnsupported, got %v", err)
		}
	}
	if err := checkABI(termite.ABIVersion()); err != nil {
		t.Fatalf("the library under test: %v", err)
	}
}
