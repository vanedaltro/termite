# Form wizard (Python)

A three-step sign-up form: account details, a plan, and a review page. Each
step is validated before the next one opens, and submitting prints the
answers as JSON.

```sh
pipx run form_wizard.py
pipx run form_wizard.py > answers.json   # the JSON goes to standard output
```

`form_wizard.py` is a single file with [PEP 723](https://peps.python.org/pep-0723/)
inline metadata (`dependencies = ["termite-tui>=0.5"]`), so `pipx run`
(pipx 1.4 or later) installs [`termite-tui`](../../../docs/install.md#from-pypi)
into a cached environment and runs it. The wheel bundles the native library.
With `termite-tui` already installed, `python3 form_wizard.py` works too.

| Key | Action |
| --- | --- |
| Tab | moves between fields and buttons |
| Enter in a field | moves to the next field, or validates the step |
| Enter on a button, a click | presses it |
| Ctrl+N, Ctrl+B | next and previous step |
| Escape | cancels (nothing is printed) |

## How it works

- `compose()` yields every step at once, each a `Vertical` with an id.
  `show_step()` hides the others with `widget.display = False`, which keeps
  their widgets and values, so going back shows what was typed.
- `problems(step)` returns `(selector, message)` pairs. The Next handler
  shows the messages in one line and focuses the first field to fix.
- The seats field is `Input(type="integer", max_length=3)`, so the runtime
  rejects other characters as they are typed; the range check lives in
  `problems()`.
- The app is `App[Dict[str, Any]]`: `self.exit(answers)` ends `run()`,
  which returns the answers, or `None` when Escape cancels.

Add a step by composing another `Vertical(id="step-3", classes="step")`,
appending its name to `STEPS` and its checks to `problems()`.

## Test

`test_form_wizard.py` drives the wizard headless with
[`run_test`](../../../docs/python-apps.md#test-apps-with-run_test), the way a
user would: it types, presses Enter and Tab, clicks buttons, picks a plan in
the drop-down, goes back and submits, then checks the returned answers.
Run it from this directory with `termite-tui` installed
(`python3 -m pip install termite-tui pytest`):

```sh
python3 test_form_wizard.py      # or: pytest
```

In a Termite checkout, CI runs it against the library built from source
(see [the cookbook guide](../../../docs/cookbook.md#python-and-go-starters)):

```sh
cargo build --locked -p termite-tui-ffi
python3 tests/verify_cookbook_bindings.py --python-only
```
