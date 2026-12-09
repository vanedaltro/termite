// Command godoc writes the exported API of Go packages as JSON for the
// website's Go reference (site/build.py). It uses only the standard library:
// go/build picks each package's files for linux/amd64 with cgo enabled, so
// the output does not depend on the host, and go/doc collects the exported
// declarations with their doc comments.
//
//	go run . -root ../../bindings/go -module github.com/vanedaltro/termite/bindings/go . tui tui/ui
package main

import (
	"bytes"
	"encoding/json"
	"flag"
	"fmt"
	"go/ast"
	"go/build"
	"go/doc"
	"go/parser"
	"go/printer"
	"go/token"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"
)

// Decl is one documented declaration: a constant or variable group, a
// function, a method, or a type with the declarations go/doc associates
// with it.
type Decl struct {
	Names   []string `json:"names"`
	Doc     string   `json:"doc"`
	Code    string   `json:"code"`
	Kind    string   `json:"kind"`
	File    string   `json:"file"`
	Line    int      `json:"line"`
	Consts  []Decl   `json:"consts"`
	Vars    []Decl   `json:"vars"`
	Funcs   []Decl   `json:"funcs"`
	Methods []Decl   `json:"methods"`
}

// Package is the exported API of one package.
type Package struct {
	ImportPath string `json:"import_path"`
	Dir        string `json:"dir"`
	Name       string `json:"name"`
	Doc        string `json:"doc"`
	Consts     []Decl `json:"consts"`
	Vars       []Decl `json:"vars"`
	Funcs      []Decl `json:"funcs"`
	Types      []Decl `json:"types"`
}

type loader struct {
	fset  *token.FileSet
	files []*ast.File
	root  string
}

// fileOf returns the parsed file that holds pos, for its comments.
func (l *loader) fileOf(pos token.Pos) *ast.File {
	for _, file := range l.files {
		if file.FileStart <= pos && pos <= file.FileEnd {
			return file
		}
	}
	return nil
}

// source prints a declaration without its doc comment (shown separately) and
// without a function body, keeping the comments inside it (struct fields,
// grouped constants).
func (l *loader) source(node ast.Node) string {
	switch decl := node.(type) {
	case *ast.GenDecl:
		copied := *decl
		copied.Doc = nil
		node = &copied
	case *ast.FuncDecl:
		copied := *decl
		copied.Doc = nil
		copied.Body = nil
		node = &copied
	}
	var printed any = node
	if file := l.fileOf(node.Pos()); file != nil {
		var comments []*ast.CommentGroup
		for _, group := range file.Comments {
			if group.Pos() >= node.Pos() && group.End() <= node.End() {
				comments = append(comments, group)
			}
		}
		printed = &printer.CommentedNode{Node: node, Comments: comments}
	}
	var out bytes.Buffer
	config := printer.Config{Mode: printer.UseSpaces | printer.TabIndent, Tabwidth: 4}
	if err := config.Fprint(&out, l.fset, printed); err != nil {
		fail(err)
	}
	return out.String()
}

func (l *loader) position(node ast.Node) (string, int) {
	position := l.fset.Position(node.Pos())
	rel, err := filepath.Rel(l.root, position.Filename)
	if err != nil {
		rel = position.Filename
	}
	return filepath.ToSlash(rel), position.Line
}

func (l *loader) values(values []*doc.Value, kind string) []Decl {
	out := []Decl{}
	for _, value := range values {
		file, line := l.position(value.Decl)
		out = append(out, Decl{Names: value.Names, Doc: value.Doc, Code: l.source(value.Decl),
			Kind: kind, File: file, Line: line})
	}
	return out
}

func (l *loader) funcs(funcs []*doc.Func, kind string) []Decl {
	out := []Decl{}
	for _, fun := range funcs {
		file, line := l.position(fun.Decl)
		out = append(out, Decl{Names: []string{fun.Name}, Doc: fun.Doc, Code: l.source(fun.Decl),
			Kind: kind, File: file, Line: line})
	}
	return out
}

func load(root, module, dir string) Package {
	context := build.Default
	context.GOOS, context.GOARCH, context.CgoEnabled = "linux", "amd64", true
	context.BuildTags = nil
	abs := filepath.Join(root, filepath.FromSlash(dir))
	info, err := context.ImportDir(abs, 0)
	if err != nil {
		fail(err)
	}
	names := append(append([]string{}, info.GoFiles...), info.CgoFiles...)
	sort.Strings(names)
	l := &loader{fset: token.NewFileSet(), root: root}
	for _, name := range names {
		file, err := parser.ParseFile(l.fset, filepath.Join(abs, name), nil, parser.ParseComments)
		if err != nil {
			fail(err)
		}
		l.files = append(l.files, file)
	}
	importPath := module
	if dir != "." {
		importPath = path.Join(module, dir)
	}
	pkg, err := doc.NewFromFiles(l.fset, l.files, importPath)
	if err != nil {
		fail(err)
	}
	out := Package{ImportPath: importPath, Dir: path.Clean(dir), Name: pkg.Name, Doc: pkg.Doc,
		Consts: l.values(pkg.Consts, "const"), Vars: l.values(pkg.Vars, "var"),
		Funcs: l.funcs(pkg.Funcs, "func"), Types: []Decl{}}
	for _, typ := range pkg.Types {
		file, line := l.position(typ.Decl)
		out.Types = append(out.Types, Decl{Names: []string{typ.Name}, Doc: typ.Doc, Code: l.source(typ.Decl),
			Kind: "type", File: file, Line: line,
			Consts: l.values(typ.Consts, "const"), Vars: l.values(typ.Vars, "var"),
			Funcs: l.funcs(typ.Funcs, "func"), Methods: l.funcs(typ.Methods, "method")})
	}
	return out
}

func fail(err error) {
	fmt.Fprintln(os.Stderr, "godoc:", err)
	os.Exit(1)
}

func main() {
	root := flag.String("root", ".", "module root directory")
	module := flag.String("module", "", "module path of the root directory")
	flag.Parse()
	if *module == "" || flag.NArg() == 0 {
		fail(fmt.Errorf("usage: godoc -root DIR -module PATH PACKAGE_DIR..."))
	}
	abs, err := filepath.Abs(*root)
	if err != nil {
		fail(err)
	}
	packages := []Package{}
	for _, dir := range flag.Args() {
		packages = append(packages, load(abs, *module, strings.TrimPrefix(dir, "./")))
	}
	encoder := json.NewEncoder(os.Stdout)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", " ")
	if err := encoder.Encode(packages); err != nil {
		fail(err)
	}
}
