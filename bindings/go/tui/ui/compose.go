package ui

// Composer collects the widgets a Compose method yields. Add appends
// widgets; With opens a container whose children are added inside fn:
//
//	func (t *Todo) Compose(c *ui.Composer) {
//		c.Add(ui.NewLabel("Termite to-do", ui.ID("title")))
//		c.With(ui.NewVertical(ui.ID("tasks")), func() {
//			c.Add(NewTask("Buy milk"))
//		})
//	}
type Composer struct {
	stack  []*Widget
	result []*Widget
}

// Add yields widgets into the innermost open container, or the result.
func (c *Composer) Add(elements ...Element) {
	for _, element := range elements {
		c.place(adopt(element))
	}
}

// With yields container and adds the widgets fn yields to it.
func (c *Composer) With(container Element, fn func()) {
	w := adopt(container)
	c.stack = append(c.stack, w)
	defer func() {
		c.stack = c.stack[:len(c.stack)-1]
		c.place(w)
	}()
	fn()
}

func (c *Composer) place(w *Widget) {
	if len(c.stack) > 0 {
		c.stack[len(c.stack)-1].addChild(w)
	} else {
		c.result = append(c.result, w)
	}
}

// composeChildren runs node's Compose and returns its top-level widgets.
func composeChildren(node *Widget) []*Widget {
	component, ok := node.self.(Component)
	if !ok {
		return nil
	}
	composer := &Composer{}
	component.Compose(composer)
	return composer.result
}
