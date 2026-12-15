// Command termite-install downloads the prebuilt Termite C library that
// matches this Go module's version, verifies its SHA-256 checksum, unpacks it
// and prints the cgo settings that build the termite packages against it.
//
//	eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@v0.6.0)"
//	go build ./...
//
// The version comes from the module version `go run` resolved (the Go
// module is tagged bindings/go/vX.Y.Z alongside each vX.Y.Z release); pass
// -version to choose another. The archive is the release asset
// termite-VERSION-TARGET.tar.gz (.zip on Windows) and its .sha256 file; the
// download is refused unless the archive's SHA-256 matches that file, and
// -sha256 additionally pins the expected checksum. The library is installed
// in the user cache directory (termite/VERSION/TARGET) unless -dir says
// otherwise, and an existing installation is reused unless -force is given.
//
// Standard output receives shell `export` lines for CGO_CFLAGS, CGO_LDFLAGS
// and PKG_CONFIG_PATH (or JSON with -format json); progress goes to
// standard error.
package main

import (
	"archive/tar"
	"archive/zip"
	"compress/gzip"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"net/http"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"runtime"
	"runtime/debug"
	"strings"
	"time"
)

const releases = "https://github.com/vanedaltro/termite/releases/download"

var versionPattern = regexp.MustCompile(`^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$`)

// installConfig selects what to install and where.
type installConfig struct {
	Version string // release version without the leading v, such as 0.5.0
	Target  string // Rust target triple of the archive
	Dir     string // installation directory
	BaseURL string // directory URL that holds the archives
	SHA256  string // optional expected archive checksum
	Force   bool   // replace an existing installation
	Log     io.Writer
	Client  *http.Client
}

// installResult describes an installed library.
type installResult struct {
	Version       string `json:"version"`
	Target        string `json:"target"`
	Dir           string `json:"dir"`
	Include       string `json:"include"`
	Lib           string `json:"lib"`
	Bin           string `json:"bin,omitempty"`
	PkgConfigPath string `json:"pkg_config_path"`
	CgoCFlags     string `json:"cgo_cflags"`
	CgoLDFlags    string `json:"cgo_ldflags"`
	Reused        bool   `json:"reused"`
}

func main() {
	if err := run(os.Args[1:], os.Stdout, os.Stderr); err != nil {
		fmt.Fprintln(os.Stderr, "termite-install:", err)
		os.Exit(1)
	}
}

func run(args []string, stdout, stderr io.Writer) error {
	flags := flag.NewFlagSet("termite-install", flag.ContinueOnError)
	flags.SetOutput(stderr)
	version := flags.String("version", "", "Termite release `version` (default: this module's version)")
	target := flags.String("target", "", "Rust target `triple` of the archive (default: this platform)")
	dir := flags.String("dir", "", "installation `directory` (default: the user cache directory)")
	baseURL := flags.String("base-url", "", "`URL` of the directory that holds the archives (default: the GitHub release)")
	pin := flags.String("sha256", "", "expected SHA-256 `checksum` of the archive")
	force := flags.Bool("force", false, "replace an existing installation")
	format := flags.String("format", "sh", "output `format`: sh or json")
	if err := flags.Parse(args); err != nil {
		return err
	}
	if flags.NArg() != 0 {
		return fmt.Errorf("unexpected arguments %q", flags.Args())
	}
	if *format != "sh" && *format != "json" {
		return fmt.Errorf("-format must be sh or json, not %q", *format)
	}
	config := installConfig{Version: *version, Target: *target, Dir: *dir, BaseURL: *baseURL, SHA256: *pin, Force: *force, Log: stderr}
	if config.Version == "" {
		info, _ := debug.ReadBuildInfo()
		v, err := moduleVersion(info)
		if err != nil {
			return err
		}
		config.Version = v
	}
	if config.Target == "" {
		t, err := targetFor(runtime.GOOS, runtime.GOARCH, muslHost())
		if err != nil {
			return err
		}
		config.Target = t
	}
	result, err := installArchive(config)
	if err != nil {
		return err
	}
	if *format == "json" {
		encoder := json.NewEncoder(stdout)
		encoder.SetIndent("", "  ")
		return encoder.Encode(result)
	}
	_, err = io.WriteString(stdout, shellExports(result))
	return err
}

// moduleVersion is the release version of the module `go run` built, such
// as 0.6.0 for github.com/vanedaltro/termite/bindings/go@v0.6.0.
func moduleVersion(info *debug.BuildInfo) (string, error) {
	if info == nil {
		return "", errors.New("no build information; pass -version")
	}
	v := strings.TrimPrefix(info.Main.Version, "v")
	if !versionPattern.MatchString(v) {
		return "", fmt.Errorf("module version %q is not a release (run it as ...termite-install@vX.Y.Z or pass -version)", info.Main.Version)
	}
	return v, nil
}

// targetFor maps a Go platform to the release archive's Rust target.
func targetFor(goos, goarch string, musl bool) (string, error) {
	arch := map[string]string{"amd64": "x86_64", "arm64": "aarch64"}[goarch]
	if arch == "" {
		return "", fmt.Errorf("no prebuilt Termite library for %s/%s", goos, goarch)
	}
	switch goos {
	case "darwin":
		return arch + "-apple-darwin", nil
	case "linux":
		if musl {
			return arch + "-unknown-linux-musl", nil
		}
		return arch + "-unknown-linux-gnu", nil
	case "windows":
		return arch + "-pc-windows-msvc", nil
	}
	return "", fmt.Errorf("no prebuilt Termite library for %s/%s", goos, goarch)
}

// muslHost reports whether this Linux system uses the musl C library.
func muslHost() bool {
	if runtime.GOOS != "linux" {
		return false
	}
	matches, _ := filepath.Glob("/lib/ld-musl-*.so.1")
	return len(matches) > 0
}

func archiveName(version, target string) string {
	if strings.HasSuffix(target, "-windows-msvc") {
		return fmt.Sprintf("termite-%s-%s.zip", version, target)
	}
	return fmt.Sprintf("termite-%s-%s.tar.gz", version, target)
}

// installArchive downloads, verifies and unpacks the archive the config names.
func installArchive(config installConfig) (installResult, error) {
	if !versionPattern.MatchString(config.Version) {
		return installResult{}, fmt.Errorf("%q is not a release version such as 0.5.0", config.Version)
	}
	if t, err := targetFor(goosOf(config.Target), goarchOf(config.Target), strings.HasSuffix(config.Target, "-musl")); err != nil || t != config.Target {
		return installResult{}, fmt.Errorf("unknown target %q", config.Target)
	}
	if config.SHA256 != "" && !isSHA256(config.SHA256) {
		return installResult{}, fmt.Errorf("-sha256 %q is not a hexadecimal SHA-256 checksum", config.SHA256)
	}
	log := config.Log
	if log == nil {
		log = io.Discard
	}
	if config.Dir == "" {
		cache, err := os.UserCacheDir()
		if err != nil {
			return installResult{}, fmt.Errorf("no user cache directory (%v); pass -dir", err)
		}
		config.Dir = filepath.Join(cache, "termite", config.Version, config.Target)
	}
	dir, err := filepath.Abs(config.Dir)
	if err != nil {
		return installResult{}, err
	}
	if config.BaseURL == "" {
		config.BaseURL = releases + "/v" + config.Version
	}
	if config.Client == nil {
		config.Client = &http.Client{Timeout: 10 * time.Minute}
	}

	if !config.Force && installed(dir) {
		fmt.Fprintf(log, "Termite %s (%s) is already installed in %s\n", config.Version, config.Target, dir)
		result := describe(config.Version, config.Target, dir)
		result.Reused = true
		return result, nil
	}

	name := archiveName(config.Version, config.Target)
	url := strings.TrimSuffix(config.BaseURL, "/") + "/" + name
	if err := os.MkdirAll(filepath.Dir(dir), 0o755); err != nil {
		return installResult{}, err
	}
	work, err := os.MkdirTemp(filepath.Dir(dir), ".termite-install-")
	if err != nil {
		return installResult{}, err
	}
	defer os.RemoveAll(work)

	fmt.Fprintf(log, "Downloading %s\n", url)
	archive := filepath.Join(work, name)
	digest, err := download(config.Client, url, archive)
	if err != nil {
		return installResult{}, err
	}
	expected, err := fetchChecksum(config.Client, url+".sha256", name)
	if err != nil {
		return installResult{}, err
	}
	if digest != expected {
		return installResult{}, fmt.Errorf("%s has SHA-256 %s, but %s.sha256 records %s", name, digest, name, expected)
	}
	if config.SHA256 != "" && digest != strings.ToLower(config.SHA256) {
		return installResult{}, fmt.Errorf("%s has SHA-256 %s, not the expected %s", name, digest, strings.ToLower(config.SHA256))
	}
	fmt.Fprintf(log, "Verified SHA-256 %s\n", digest)

	top := strings.TrimSuffix(strings.TrimSuffix(name, ".zip"), ".tar.gz")
	unpacked := filepath.Join(work, "unpacked")
	if strings.HasSuffix(name, ".zip") {
		err = extractZip(archive, top, unpacked)
	} else {
		err = extractTarGz(archive, top, unpacked)
	}
	if err != nil {
		return installResult{}, fmt.Errorf("unpacking %s: %w", name, err)
	}
	if !installed(unpacked) {
		return installResult{}, fmt.Errorf("%s has no lib/pkgconfig/termite.pc or include/termite.h", name)
	}
	if err := os.RemoveAll(dir); err != nil {
		return installResult{}, err
	}
	if err := os.Rename(unpacked, dir); err != nil {
		return installResult{}, err
	}
	fmt.Fprintf(log, "Installed Termite %s (%s) in %s\n", config.Version, config.Target, dir)
	return describe(config.Version, config.Target, dir), nil
}

func goosOf(target string) string {
	switch {
	case strings.HasSuffix(target, "-apple-darwin"):
		return "darwin"
	case strings.Contains(target, "-unknown-linux-"):
		return "linux"
	case strings.HasSuffix(target, "-pc-windows-msvc"):
		return "windows"
	}
	return ""
}

func goarchOf(target string) string {
	switch {
	case strings.HasPrefix(target, "x86_64-"):
		return "amd64"
	case strings.HasPrefix(target, "aarch64-"):
		return "arm64"
	}
	return ""
}

func isSHA256(s string) bool {
	b, err := hex.DecodeString(s)
	return err == nil && len(b) == sha256.Size
}

func installed(dir string) bool {
	for _, file := range []string{"lib/pkgconfig/termite.pc", "include/termite.h"} {
		if info, err := os.Stat(filepath.Join(dir, filepath.FromSlash(file))); err != nil || !info.Mode().IsRegular() {
			return false
		}
	}
	return true
}

func get(client *http.Client, url string) (*http.Response, error) {
	response, err := client.Get(url)
	if err != nil {
		return nil, err
	}
	if response.StatusCode != http.StatusOK {
		response.Body.Close()
		return nil, fmt.Errorf("GET %s: %s", url, response.Status)
	}
	return response, nil
}

// download saves url to file and returns its SHA-256.
func download(client *http.Client, url, file string) (string, error) {
	response, err := get(client, url)
	if err != nil {
		return "", err
	}
	defer response.Body.Close()
	out, err := os.Create(file)
	if err != nil {
		return "", err
	}
	hash := sha256.New()
	if _, err := io.Copy(io.MultiWriter(out, hash), response.Body); err != nil {
		out.Close()
		return "", fmt.Errorf("GET %s: %w", url, err)
	}
	if err := out.Close(); err != nil {
		return "", err
	}
	return hex.EncodeToString(hash.Sum(nil)), nil
}

// fetchChecksum reads a `sha256sum` line ("HEX  NAME") for name.
func fetchChecksum(client *http.Client, url, name string) (string, error) {
	response, err := get(client, url)
	if err != nil {
		return "", err
	}
	defer response.Body.Close()
	body, err := io.ReadAll(io.LimitReader(response.Body, 4096))
	if err != nil {
		return "", err
	}
	fields := strings.Fields(string(body))
	if len(fields) == 0 || !isSHA256(fields[0]) {
		return "", fmt.Errorf("%s does not start with a SHA-256 checksum", url)
	}
	if len(fields) > 1 && strings.TrimPrefix(fields[1], "*") != name {
		return "", fmt.Errorf("%s is the checksum of %s, not %s", url, fields[1], name)
	}
	return strings.ToLower(fields[0]), nil
}

// member maps an archive entry to its path below the top-level directory,
// refusing anything that would land outside it.
func member(entry, top string) (string, bool, error) {
	clean := path.Clean(strings.ReplaceAll(entry, "\\", "/"))
	if clean == top || clean == "." {
		return "", false, nil
	}
	rest, ok := strings.CutPrefix(clean, top+"/")
	if !ok || path.IsAbs(clean) || rest == ".." || strings.HasPrefix(rest, "../") || strings.Contains(rest, ":") {
		return "", false, fmt.Errorf("entry %q is outside %s/", entry, top)
	}
	return rest, true, nil
}

func writeFile(dest, rel string, mode os.FileMode, content io.Reader) error {
	file := filepath.Join(dest, filepath.FromSlash(rel))
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		return err
	}
	perm := os.FileMode(0o644)
	if mode&0o111 != 0 {
		perm = 0o755
	}
	out, err := os.OpenFile(file, os.O_CREATE|os.O_EXCL|os.O_WRONLY, perm)
	if err != nil {
		return err
	}
	if _, err := io.Copy(out, io.LimitReader(content, 1<<30)); err != nil {
		out.Close()
		return err
	}
	return out.Close()
}

func extractTarGz(archive, top, dest string) error {
	file, err := os.Open(archive)
	if err != nil {
		return err
	}
	defer file.Close()
	gz, err := gzip.NewReader(file)
	if err != nil {
		return err
	}
	reader := tar.NewReader(gz)
	if err := os.MkdirAll(dest, 0o755); err != nil {
		return err
	}
	for {
		header, err := reader.Next()
		if err == io.EOF {
			return nil
		}
		if err != nil {
			return err
		}
		rel, ok, err := member(header.Name, top)
		if err != nil {
			return err
		}
		switch header.Typeflag {
		case tar.TypeDir:
			if ok {
				if err := os.MkdirAll(filepath.Join(dest, filepath.FromSlash(rel)), 0o755); err != nil {
					return err
				}
			}
		case tar.TypeReg:
			if !ok {
				return fmt.Errorf("entry %q is not a file below %s/", header.Name, top)
			}
			if err := writeFile(dest, rel, os.FileMode(header.Mode), reader); err != nil {
				return err
			}
		case tar.TypeXGlobalHeader, tar.TypeXHeader:
		default:
			return fmt.Errorf("entry %q is not a regular file or directory", header.Name)
		}
	}
}

func extractZip(archive, top, dest string) error {
	reader, err := zip.OpenReader(archive)
	if err != nil {
		return err
	}
	defer reader.Close()
	if err := os.MkdirAll(dest, 0o755); err != nil {
		return err
	}
	for _, entry := range reader.File {
		rel, ok, err := member(entry.Name, top)
		if err != nil {
			return err
		}
		if !ok || strings.HasSuffix(entry.Name, "/") || strings.HasSuffix(entry.Name, "\\") {
			continue
		}
		if !entry.Mode().IsRegular() {
			return fmt.Errorf("entry %q is not a regular file", entry.Name)
		}
		content, err := entry.Open()
		if err != nil {
			return err
		}
		err = writeFile(dest, rel, entry.Mode(), content)
		content.Close()
		if err != nil {
			return err
		}
	}
	return nil
}

func describe(version, target, dir string) installResult {
	slash := filepath.ToSlash(dir)
	result := installResult{
		Version:       version,
		Target:        target,
		Dir:           dir,
		Include:       filepath.Join(dir, "include"),
		Lib:           filepath.Join(dir, "lib"),
		PkgConfigPath: filepath.Join(dir, "lib", "pkgconfig"),
		CgoCFlags:     cgoFlag("-I" + slash + "/include"),
	}
	if strings.HasSuffix(target, "-windows-msvc") {
		// MinGW links termite_ffi.dll directly; the program finds it on PATH
		// or next to the executable.
		result.Bin = filepath.Join(dir, "bin")
		result.CgoLDFlags = cgoFlag("-L" + slash + "/bin")
	} else {
		result.CgoLDFlags = cgoFlag("-L"+slash+"/lib") + " " + cgoFlag("-Wl,-rpath,"+slash+"/lib")
	}
	return result
}

// cgoFlag quotes one cgo flag that contains spaces, as CGO_CFLAGS expects.
func cgoFlag(flag string) string {
	if strings.ContainsAny(flag, " \t") {
		return `"` + flag + `"`
	}
	return flag
}

func shellQuote(s string) string {
	return "'" + strings.ReplaceAll(s, "'", `'\''`) + "'"
}

// shellExports renders the result as POSIX shell export lines.
func shellExports(result installResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "export CGO_ENABLED=1\n")
	fmt.Fprintf(&b, "export CGO_CFLAGS=%s\n", shellQuote(result.CgoCFlags))
	fmt.Fprintf(&b, "export CGO_LDFLAGS=%s\n", shellQuote(result.CgoLDFlags))
	fmt.Fprintf(&b, "export PKG_CONFIG_PATH=%s\"${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}\"\n",
		shellQuote(filepath.ToSlash(result.PkgConfigPath)))
	if result.Bin != "" {
		fmt.Fprintf(&b, "# Put %s on PATH, or copy termite_ffi.dll next to your program.\n", result.Bin)
	}
	return b.String()
}
