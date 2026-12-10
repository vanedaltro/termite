//go:build cgo

package termite

import "strconv"

// Scene is a document value suitable for encoding/json.
type Scene map[string]any

// LabelNode is a label node document, styled when style is not nil.
func LabelNode(key uint64, text string, style *Style) Scene {
	node := Scene{"key": key, "kind": "label", "text": text}
	if style != nil {
		node["style"] = Scene{
			"foreground": style.Foreground,
			"background": style.Background,
			"bold":       style.Bold,
		}
	}
	return node
}

// RowNode is a row node document that lays its children out side by side.
func RowNode(key uint64, children ...Scene) Scene {
	return group(key, "row", children)
}

// ColumnNode is a column node document that stacks its children.
func ColumnNode(key uint64, children ...Scene) Scene {
	return group(key, "column", children)
}

func group(key uint64, kind string, children []Scene) Scene {
	if children == nil {
		children = []Scene{}
	}
	return Scene{"key": key, "kind": kind, "children": children}
}

// TableRow is a table row document whose cells are keyed by column key.
func TableRow(key uint64, cells map[uint64]string) Scene {
	values := make(map[string]string, len(cells))
	for column, text := range cells {
		values[strconv.FormatUint(column, 10)] = text
	}
	return Scene{"key": key, "cells": values}
}
