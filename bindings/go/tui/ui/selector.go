package ui

import (
	"fmt"
	"strings"
	"sync"
	"unicode"
)

// compound is one simple selector: an optional type name, id and classes.
type compound struct {
	typeName string
	id       string
	classes  []string
}

func (c compound) match(w *Widget) bool {
	if c.typeName != "" && c.typeName != "*" {
		found := false
		for _, name := range w.typeClasses() {
			if name == c.typeName {
				found = true
				break
			}
		}
		if !found {
			return false
		}
	}
	if c.id != "" && w.id != c.id {
		return false
	}
	for _, class := range c.classes {
		if !w.HasClass(class) {
			return false
		}
	}
	return true
}

// link is a compound and the combinator joining it to the previous one:
// "" for the first, " " for a descendant and ">" for a child.
type link struct {
	combinator string
	compound   compound
}

// selector is a comma list of compound chains.
type selector struct {
	alternatives [][]link
}

var selectorCache sync.Map // string -> *selector

// parseSelector parses "#id", ".cls", "Type", "A > B", "A B" and comma lists.
func parseSelector(text string) (*selector, error) {
	if cached, ok := selectorCache.Load(text); ok {
		return cached.(*selector), nil
	}
	parsed := &selector{}
	for _, part := range strings.Split(text, ",") {
		part = strings.TrimSpace(part)
		if part == "" {
			return nil, fmt.Errorf("ui: empty selector in %q", text)
		}
		var chain []link
		combinator := ""
		current := compound{}
		started := false
		finish := func() {
			if started {
				chain = append(chain, link{combinator, current})
			}
			current, started = compound{}, false
		}
		for index := 0; index < len(part); {
			char := part[index]
			switch {
			case char == ' ' || char == '>' || char == '\t':
				finish()
				combinator = " "
				for index < len(part) && (part[index] == ' ' || part[index] == '>' || part[index] == '\t') {
					if part[index] == '>' {
						combinator = ">"
					}
					index++
				}
				continue
			case char == '*':
				if started {
					return nil, fmt.Errorf("ui: unsupported selector %q", text)
				}
				current.typeName, started = "*", true
				index++
				continue
			case char == '#' || char == '.':
				end := identifierEnd(part, index+1)
				if end == index+1 {
					return nil, fmt.Errorf("ui: unsupported selector %q at %q", text, part[index:])
				}
				if char == '#' {
					current.id = part[index+1 : end]
				} else {
					current.classes = append(current.classes, part[index+1:end])
				}
				started = true
				index = end
				continue
			case isIdentifierStart(rune(char)):
				if started {
					return nil, fmt.Errorf("ui: unsupported selector %q", text)
				}
				end := identifierEnd(part, index)
				current.typeName, started = part[index:end], true
				index = end
				continue
			default:
				return nil, fmt.Errorf("ui: unsupported selector %q at %q", text, part[index:])
			}
		}
		finish()
		if len(chain) == 0 {
			return nil, fmt.Errorf("ui: empty selector %q", text)
		}
		parsed.alternatives = append(parsed.alternatives, chain)
	}
	selectorCache.Store(text, parsed)
	return parsed, nil
}

func isIdentifierStart(char rune) bool {
	return char == '_' || char < unicode.MaxASCII && unicode.IsLetter(char)
}

func identifierEnd(text string, start int) int {
	end := start
	for end < len(text) {
		char := text[end]
		if char == '_' || char == '-' || char >= '0' && char <= '9' || char >= 'a' && char <= 'z' || char >= 'A' && char <= 'Z' {
			end++
			continue
		}
		break
	}
	return end
}

func (s *selector) match(w *Widget) bool {
	for _, chain := range s.alternatives {
		if matchChain(chain, len(chain)-1, w) {
			return true
		}
	}
	return false
}

func matchChain(chain []link, index int, w *Widget) bool {
	if !chain[index].compound.match(w) {
		return false
	}
	if index == 0 {
		return true
	}
	parent := w.parent
	if chain[index].combinator == ">" {
		return parent != nil && matchChain(chain, index-1, parent)
	}
	for ; parent != nil; parent = parent.parent {
		if matchChain(chain, index-1, parent) {
			return true
		}
	}
	return false
}

// MatchSelector reports whether element matches a selector.
func MatchSelector(selectorText string, element Element) (bool, error) {
	parsed, err := parseSelector(selectorText)
	if err != nil {
		return false, err
	}
	return parsed.match(element.widget()), nil
}

// RewriteTypeSelectors turns the type selectors of css that name widget
// types (identifiers starting with an upper-case letter, such as Button or
// a Stopwatch of your own) into class selectors, since every node carries
// its widget type names as classes. Lower-case names stay runtime kind
// selectors (button, editor, ...). Declarations, comments and strings are
// copied as written. The Python layer does the same for its widget classes.
func RewriteTypeSelectors(css string) string {
	var out strings.Builder
	segment := 0
	for index := 0; index < len(css); {
		switch {
		case strings.HasPrefix(css[index:], "/*"):
			end := strings.Index(css[index+2:], "*/")
			if end < 0 {
				index = len(css)
			} else {
				index += end + 4
			}
			continue
		case css[index] == '"' || css[index] == '\'':
			quote := css[index]
			index++
			for index < len(css) && css[index] != quote {
				if css[index] == '\\' {
					index++
				}
				index++
			}
			index++
			continue
		case css[index] == '{':
			out.WriteString(rewritePrelude(css[segment:index]))
			out.WriteByte('{')
			segment = index + 1
		case css[index] == '}' || css[index] == ';':
			out.WriteString(css[segment : index+1])
			segment = index + 1
		}
		index++
	}
	if segment < len(css) {
		out.WriteString(css[segment:])
	}
	return out.String()
}

// rewritePrelude rewrites the type selectors of one selector list.
func rewritePrelude(prelude string) string {
	var out strings.Builder
	for index := 0; index < len(prelude); {
		char := prelude[index]
		if strings.HasPrefix(prelude[index:], "/*") {
			end := strings.Index(prelude[index+2:], "*/")
			stop := len(prelude)
			if end >= 0 {
				stop = index + end + 4
			}
			out.WriteString(prelude[index:stop])
			index = stop
			continue
		}
		if char == '"' || char == '\'' {
			stop := index + 1
			for stop < len(prelude) && prelude[stop] != char {
				if prelude[stop] == '\\' {
					stop++
				}
				stop++
			}
			if stop < len(prelude) {
				stop++
			}
			out.WriteString(prelude[index:min(stop, len(prelude))])
			index = min(stop, len(prelude))
			continue
		}
		if isIdentifierStart(rune(char)) {
			end := identifierEnd(prelude, index)
			previous := byte(0)
			if index > 0 {
				previous = prelude[index-1]
			}
			if char >= 'A' && char <= 'Z' && !strings.ContainsRune("-.#:$&@%_", rune(previous)) &&
				!(previous >= '0' && previous <= '9' || previous >= 'a' && previous <= 'z' || previous >= 'A' && previous <= 'Z') {
				out.WriteByte('.')
			}
			out.WriteString(prelude[index:end])
			index = end
			continue
		}
		out.WriteByte(char)
		index++
	}
	return out.String()
}
