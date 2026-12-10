package main

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"runtime/debug"
	"strings"
	"testing"
)

type entry struct {
	name    string
	content string
	mode    int64
	kind    byte
}

func releaseEntries(top string) []entry {
	return []entry{
		{name: top + "/", kind: tar.TypeDir},
		{name: top + "/include/termite.h", content: "/* header */\n", mode: 0o644},
		{name: top + "/lib/libtermite_ffi.so", content: "\x7fELF", mode: 0o755},
		{name: top + "/lib/pkgconfig/termite.pc", content: "prefix=${pcfiledir}/../..\n", mode: 0o644},
		{name: top + "/LICENSE-MIT", content: "MIT\n", mode: 0o644},
	}
}

func tarGz(t *testing.T, entries []entry) []byte {
	t.Helper()
	var buffer bytes.Buffer
	gz := gzip.NewWriter(&buffer)
	writer := tar.NewWriter(gz)
	for _, e := range entries {
		kind := e.kind
		if kind == 0 {
			kind = tar.TypeReg
		}
		header := &tar.Header{Name: e.name, Mode: e.mode, Size: int64(len(e.content)), Typeflag: kind}
		if kind == tar.TypeDir {
			header.Mode, header.Size = 0o755, 0
		}
		if kind == tar.TypeSymlink {
			header.Linkname, header.Size = "/etc/passwd", 0
		}
		if err := writer.WriteHeader(header); err != nil {
			t.Fatal(err)
		}
		if kind == tar.TypeReg {
			if _, err := writer.Write([]byte(e.content)); err != nil {
				t.Fatal(err)
			}
		}
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}
	if err := gz.Close(); err != nil {
		t.Fatal(err)
	}
	return buffer.Bytes()
}

func zipArchive(t *testing.T, entries []entry) []byte {
	t.Helper()
	var buffer bytes.Buffer
	writer := zip.NewWriter(&buffer)
	for _, e := range entries {
		if e.kind == tar.TypeDir {
			continue
		}
		w, err := writer.Create(e.name)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := w.Write([]byte(e.content)); err != nil {
			t.Fatal(err)
		}
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}
	return buffer.Bytes()
}

func digest(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}

// serve publishes files by name and counts the requests.
func serve(t *testing.T, files map[string][]byte) (*httptest.Server, *int) {
	t.Helper()
	requests := new(int)
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		*requests++
		data, ok := files[strings.TrimPrefix(r.URL.Path, "/")]
		if !ok {
			http.NotFound(w, r)
			return
		}
		w.Write(data)
	}))
	t.Cleanup(server.Close)
	return server, requests
}

func release(t *testing.T, target string, archive []byte, sidecar string) (*httptest.Server, *int) {
	name := archiveName("1.2.3", target)
	if sidecar == "" {
		sidecar = digest(archive) + "  " + name + "\n"
	}
	return serve(t, map[string][]byte{name: archive, name + ".sha256": []byte(sidecar)})
}

func TestTargetFor(t *testing.T) {
	cases := []struct {
		goos, goarch string
		musl         bool
		want         string
	}{
		{"darwin", "arm64", false, "aarch64-apple-darwin"},
		{"darwin", "amd64", false, "x86_64-apple-darwin"},
		{"linux", "amd64", false, "x86_64-unknown-linux-gnu"},
		{"linux", "arm64", false, "aarch64-unknown-linux-gnu"},
		{"linux", "amd64", true, "x86_64-unknown-linux-musl"},
		{"linux", "arm64", true, "aarch64-unknown-linux-musl"},
		{"windows", "amd64", false, "x86_64-pc-windows-msvc"},
		{"windows", "arm64", false, "aarch64-pc-windows-msvc"},
	}
	for _, c := range cases {
		got, err := targetFor(c.goos, c.goarch, c.musl)
		if err != nil || got != c.want {
			t.Errorf("targetFor(%s, %s, %v) = %q, %v; want %q", c.goos, c.goarch, c.musl, got, err, c.want)
		}
	}
	for _, platform := range [][2]string{{"linux", "386"}, {"freebsd", "amd64"}, {"js", "wasm"}} {
		if got, err := targetFor(platform[0], platform[1], false); err == nil {
			t.Errorf("targetFor(%s, %s) = %q, want an error", platform[0], platform[1], got)
		}
	}
}

func TestModuleVersion(t *testing.T) {
	for version, want := range map[string]string{"v0.5.0": "0.5.0", "v1.2.3-rc.1": "1.2.3-rc.1"} {
		got, err := moduleVersion(&debug.BuildInfo{Main: debug.Module{Version: version}})
		if err != nil || got != want {
			t.Errorf("moduleVersion(%q) = %q, %v; want %q", version, got, err, want)
		}
	}
	for _, version := range []string{"", "(devel)", "v0.0.0-20261206120000-abcdef123456", "v0.5.0+dirty"} {
		if got, err := moduleVersion(&debug.BuildInfo{Main: debug.Module{Version: version}}); err == nil {
			t.Errorf("moduleVersion(%q) = %q, want an error", version, got)
		}
	}
	if _, err := moduleVersion(nil); err == nil {
		t.Error("moduleVersion(nil) succeeded")
	}
}

func TestInstallVerifiesAndUnpacks(t *testing.T) {
	target := "x86_64-unknown-linux-gnu"
	archive := tarGz(t, releaseEntries("termite-1.2.3-"+target))
	server, requests := release(t, target, archive, "")
	dir := filepath.Join(t.TempDir(), "with space", "termite")

	result, err := installArchive(installConfig{Version: "1.2.3", Target: target, Dir: dir, BaseURL: server.URL, SHA256: strings.ToUpper(digest(archive))})
	if err != nil {
		t.Fatal(err)
	}
	header, err := os.ReadFile(filepath.Join(dir, "include", "termite.h"))
	if err != nil || string(header) != "/* header */\n" {
		t.Fatalf("include/termite.h = %q, %v", header, err)
	}
	info, err := os.Stat(filepath.Join(dir, "lib", "libtermite_ffi.so"))
	if err != nil || info.Mode().Perm()&0o100 == 0 {
		t.Fatalf("lib/libtermite_ffi.so: %v, %v", info, err)
	}
	slash := filepath.ToSlash(dir)
	if result.CgoCFlags != `"-I`+slash+`/include"` {
		t.Errorf("CgoCFlags = %s", result.CgoCFlags)
	}
	if result.CgoLDFlags != `"-L`+slash+`/lib" "-Wl,-rpath,`+slash+`/lib"` {
		t.Errorf("CgoLDFlags = %s", result.CgoLDFlags)
	}
	exports := shellExports(result)
	for _, want := range []string{"export CGO_CFLAGS='\"-I" + slash + "/include\"'\n", "export PKG_CONFIG_PATH='" + slash + "/lib/pkgconfig'"} {
		if !strings.Contains(exports, want) {
			t.Errorf("exports lack %q:\n%s", want, exports)
		}
	}
	if leftovers, _ := filepath.Glob(filepath.Join(filepath.Dir(dir), ".termite-install-*")); len(leftovers) != 0 {
		t.Errorf("temporary directories left behind: %v", leftovers)
	}

	// A second run reuses the installation without downloading.
	before := *requests
	again, err := installArchive(installConfig{Version: "1.2.3", Target: target, Dir: dir, BaseURL: server.URL})
	if err != nil || !again.Reused || *requests != before {
		t.Fatalf("reinstall: reused %v, %v, %d new requests", again.Reused, err, *requests-before)
	}
	// -force downloads again.
	forced, err := installArchive(installConfig{Version: "1.2.3", Target: target, Dir: dir, BaseURL: server.URL, Force: true})
	if err != nil || forced.Reused || *requests == before {
		t.Fatalf("forced install: reused %v, %v", forced.Reused, err)
	}
}

func TestInstallUnpacksWindowsZip(t *testing.T) {
	target := "aarch64-pc-windows-msvc"
	top := "termite-1.2.3-" + target
	entries := append(releaseEntries(top), entry{name: top + "/bin/termite_ffi.dll", content: "MZ"})
	server, _ := release(t, target, zipArchive(t, entries), "")
	dir := t.TempDir() + "/termite"
	result, err := installArchive(installConfig{Version: "1.2.3", Target: target, Dir: dir, BaseURL: server.URL})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(filepath.Join(dir, "bin", "termite_ffi.dll")); err != nil {
		t.Fatal(err)
	}
	if want := "-L" + filepath.ToSlash(result.Dir) + "/bin"; result.CgoLDFlags != want {
		t.Errorf("CgoLDFlags = %s, want %s", result.CgoLDFlags, want)
	}
	if !strings.Contains(shellExports(result), "termite_ffi.dll") {
		t.Error("the exports do not mention the DLL")
	}
}

func TestInstallRefusesBadChecksums(t *testing.T) {
	target := "aarch64-apple-darwin"
	archive := tarGz(t, releaseEntries("termite-1.2.3-"+target))
	name := archiveName("1.2.3", target)
	cases := map[string]struct {
		sidecar, pin, want string
	}{
		"sidecar mismatch": {sidecar: strings.Repeat("0", 64) + "  " + name, want: "records"},
		"pin mismatch":     {pin: strings.Repeat("a", 64), want: "not the expected"},
		"wrong file":       {sidecar: digest(archive) + "  termite-9.9.9.tar.gz", want: "not " + name},
		"not a checksum":   {sidecar: "<html>", want: "does not start"},
	}
	for label, c := range cases {
		t.Run(label, func(t *testing.T) {
			server, _ := release(t, target, archive, c.sidecar)
			dir := filepath.Join(t.TempDir(), "termite")
			_, err := installArchive(installConfig{Version: "1.2.3", Target: target, Dir: dir, BaseURL: server.URL, SHA256: c.pin})
			if err == nil || !strings.Contains(err.Error(), c.want) {
				t.Fatalf("Install error = %v, want one containing %q", err, c.want)
			}
			if _, err := os.Stat(dir); !os.IsNotExist(err) {
				t.Fatalf("%s exists after a refused download", dir)
			}
		})
	}
	t.Run("missing sidecar", func(t *testing.T) {
		server, _ := serve(t, map[string][]byte{name: archive})
		_, err := installArchive(installConfig{Version: "1.2.3", Target: target, Dir: filepath.Join(t.TempDir(), "x"), BaseURL: server.URL})
		if err == nil || !strings.Contains(err.Error(), "404") {
			t.Fatalf("Install error = %v, want a 404", err)
		}
	})
}

func TestInstallRefusesUnsafeArchives(t *testing.T) {
	target := "x86_64-unknown-linux-musl"
	top := "termite-1.2.3-" + target
	cases := map[string][]entry{
		"parent directory": append(releaseEntries(top), entry{name: top + "/../escape", content: "x", mode: 0o644}),
		"other top level":  append(releaseEntries(top), entry{name: "elsewhere/file", content: "x", mode: 0o644}),
		"absolute path":    append(releaseEntries(top), entry{name: "/tmp/escape", content: "x", mode: 0o644}),
		"symbolic link":    append(releaseEntries(top), entry{name: top + "/lib/link", kind: tar.TypeSymlink}),
		"no pkg-config":    releaseEntries(top)[:3],
	}
	for label, entries := range cases {
		t.Run(label, func(t *testing.T) {
			server, _ := release(t, target, tarGz(t, entries), "")
			parent := t.TempDir()
			_, err := installArchive(installConfig{Version: "1.2.3", Target: target, Dir: filepath.Join(parent, "termite"), BaseURL: server.URL})
			if err == nil {
				t.Fatal("Install accepted the archive")
			}
			if names, _ := os.ReadDir(parent); len(names) != 0 {
				t.Fatalf("files left in %s: %v", parent, names)
			}
		})
	}
}

func TestInstallRejectsBadArguments(t *testing.T) {
	for _, config := range []installConfig{
		{Version: "latest", Target: "x86_64-unknown-linux-gnu"},
		{Version: "1.2.3", Target: "riscv64gc-unknown-linux-gnu"},
		{Version: "1.2.3", Target: "x86_64-apple-darwin", SHA256: "abc"},
	} {
		config.Dir = filepath.Join(t.TempDir(), "termite")
		if _, err := installArchive(config); err == nil {
			t.Errorf("installArchive(%+v) succeeded", config)
		}
	}
}

func TestRunPrintsJSON(t *testing.T) {
	target := "x86_64-apple-darwin"
	archive := tarGz(t, releaseEntries("termite-1.2.3-"+target))
	server, _ := release(t, target, archive, "")
	var stdout, stderr bytes.Buffer
	dir := filepath.Join(t.TempDir(), "termite")
	args := []string{"-version", "1.2.3", "-target", target, "-dir", dir, "-base-url", server.URL, "-format", "json"}
	if err := run(args, &stdout, &stderr); err != nil {
		t.Fatal(err, stderr.String())
	}
	var result installResult
	if err := json.Unmarshal(stdout.Bytes(), &result); err != nil {
		t.Fatal(err)
	}
	if result.Version != "1.2.3" || result.Target != target || result.PkgConfigPath != filepath.Join(dir, "lib", "pkgconfig") {
		t.Fatalf("result = %+v", result)
	}
	if !strings.Contains(stderr.String(), "Verified SHA-256 "+digest(archive)) {
		t.Fatalf("progress output lacks the checksum:\n%s", stderr.String())
	}
	if err := run([]string{"-format", "xml", "-version", "1.2.3"}, &stdout, &stderr); err == nil {
		t.Fatal("run accepted -format xml")
	}
}
