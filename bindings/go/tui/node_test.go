package tui_test

import (
	"encoding/json"
	"reflect"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

func TestBuildersEncodeTheSceneProtocol(t *testing.T) {
	tree := tui.Column(
		tui.Label("0").ID("value").Class("big", "accent warm"),
		tui.Row(tui.Button("-").ID("dec"), tui.Button("+").ID("inc").Disabled()),
		tui.Input("").ID("name").Placeholder("Name").Password(),
		tui.Row(),
		tui.Footer(),
	)
	data, err := tui.JSON(tree)
	if err != nil {
		t.Fatal(err)
	}
	want := `{"children":[` +
		`{"classes":["big","accent","warm"],"id":"value","key":2,"kind":"label","text":"0"},` +
		`{"children":[{"action":4,"id":"dec","key":4,"kind":"button","text":"-"},` +
		`{"action":5,"disabled":true,"id":"inc","key":5,"kind":"button","text":"+"}],"key":3,"kind":"row"},` +
		`{"id":"name","key":6,"kind":"editor","mode":"field","options":{"mask":"•","placeholder":"Name"},"value":""},` +
		`{"children":[],"key":7,"kind":"row"},` +
		`{"key":8,"kind":"footer"}],"key":1,"kind":"column"}`
	if string(data) != want {
		t.Fatalf("encoded\n%s\nwant\n%s", data, want)
	}
}

func TestBuildersReturnCopies(t *testing.T) {
	base := tui.Label("a")
	styled := base.ID("x").Class("c").Set("text", "b")
	if data, _ := tui.JSON(base); string(data) != `{"key":1,"kind":"label","text":"a"}` {
		t.Fatalf("the base node changed: %s", data)
	}
	if styled.GetID() != "x" || base.GetID() != "" || styled.Kind() != "label" {
		t.Fatalf("styled %v", styled)
	}
	parent := tui.Column(tui.Label("one"))
	grown := parent.Append(tui.Label("two"))
	if len(parent.Children()) != 1 || len(grown.Children()) != 2 {
		t.Fatalf("Append changed its receiver: %d %d", len(parent.Children()), len(grown.Children()))
	}
}

func TestTableAndChartBuilders(t *testing.T) {
	table := tui.Table([]tui.TableColumn{{Header: "Name"}, {Header: "CPU", Width: 5}},
		[][]string{{"init", "1%"}, {"sh"}})
	data, err := tui.JSON(table.ID("procs"))
	if err != nil {
		t.Fatal(err)
	}
	var decoded map[string]any
	if err := json.Unmarshal(data, &decoded); err != nil {
		t.Fatal(err)
	}
	wantColumns := []any{
		map[string]any{"key": 1.0, "header": "Name"},
		map[string]any{"key": 2.0, "header": "CPU", "width": 5.0},
	}
	wantRows := []any{
		map[string]any{"key": 1.0, "cells": map[string]any{"1": "init", "2": "1%"}},
		map[string]any{"key": 2.0, "cells": map[string]any{"1": "sh", "2": ""}},
	}
	if decoded["kind"] != "table" || !reflect.DeepEqual(decoded["columns"], wantColumns) ||
		!reflect.DeepEqual(decoded["rows"], wantRows) {
		t.Fatalf("table %s", data)
	}

	chart := tui.Chart([]tui.Dataset{{Name: "cpu", Points: []tui.Point{{X: 0, Y: 1}}}},
		tui.ChartOptions{Rows: 6, XMin: tui.Float(0), XMax: tui.Float(10), YMin: tui.Float(0),
			Capacity: 3, Follow: true, TimeLabels: "elapsed", Interactive: true,
			Extra: map[string]any{"legend": nil}})
	data, err = tui.JSON(chart)
	if err != nil {
		t.Fatal(err)
	}
	want := `{"interactive":{},"key":1,"kind":"chart","presentation":{` +
		`"datasets":[{"kind":"line","name":"cpu","points":[{"x":0,"y":1}]}],"legend":null,` +
		`"live":{"capacity":3,"follow":true,"time_labels":"elapsed"},"rows":6,` +
		`"x":{"max":10,"min":0},"y":{"min":0}}}`
	if string(data) != want {
		t.Fatalf("chart\n%s\nwant\n%s", data, want)
	}
}

func TestInvalidTreesAreRejected(t *testing.T) {
	for _, item := range []struct {
		tree tui.Node
		want string
	}{
		{tui.Column(tui.Label("a").ID("x"), tui.Label("b").ID("x")), `id "x" is used twice`},
		{tui.Label("a").ID("9lives"), `id "9lives" must start`},
		{tui.Column(tui.Custom("")), "has no kind"},
	} {
		if _, err := tui.JSON(item.tree); err == nil || !strings.Contains(err.Error(), item.want) {
			t.Errorf("want %q, got %v", item.want, err)
		}
	}
}

func TestParseKey(t *testing.T) {
	for _, item := range []struct {
		name, want string
	}{
		{"q", `{"key":{"character":"q"}}`},
		{"+", `{"key":{"character":"+"}}`},
		{"ctrl++", `{"key":{"character":"+"},"modifiers":{"control":true}}`},
		{"ctrl+shift+s", `{"key":{"character":"s"},"modifiers":{"control":true,"shift":true}}`},
		{"enter", `{"key":"enter"}`},
		{"pagedown", `{"key":"page_down"}`},
		{"space", `{"key":{"character":" "}}`},
		{"f12", `{"key":{"function":12}}`},
	} {
		shortcut, err := tui.ParseKey(item.name)
		if err != nil {
			t.Errorf("%s: %v", item.name, err)
			continue
		}
		if data, _ := json.Marshal(shortcut); string(data) != item.want {
			t.Errorf("%s: %s, want %s", item.name, data, item.want)
		}
	}
	for _, bad := range []string{"", "ctrl+", "hyperdrive", "f99", "turbo+x"} {
		if _, err := tui.ParseKey(bad); err == nil {
			t.Errorf("%q should be rejected", bad)
		}
	}
}
