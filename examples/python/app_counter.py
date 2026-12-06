from termite_tui.app import App, ComposeResult, on, reactive
from termite_tui.widgets import Button, Label, Horizontal, Vertical, Footer


class Counter(App):
    CSS = "#value { color: $accent; }"          # Termite stylesheet syntax, also CSS_PATH
    BINDINGS = [("q", "quit", "Quit"), ("+", "increment", "Add")]
    count = reactive(0)

    def compose(self) -> ComposeResult:
        with Vertical():
            yield Label("0", id="value")
            with Horizontal():
                yield Button("-", id="dec")
                yield Button("+", id="inc")
        yield Footer()

    def watch_count(self, value: int) -> None:
        self.query_one("#value", Label).update(str(value))

    @on(Button.Pressed, "#inc")
    def action_increment(self) -> None:
        self.count += 1

    @on(Button.Pressed, "#dec")
    def decrement(self) -> None:
        self.count -= 1


if __name__ == "__main__":
    Counter().run()
