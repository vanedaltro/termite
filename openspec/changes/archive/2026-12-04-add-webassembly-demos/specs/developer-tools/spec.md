## ADDED Requirements

### Requirement: Live website demos

The project website SHALL run the calculator and the quick-start counter live in the browser from a WebAssembly build of the examples' own code, with no server, on the landing page and a playground page. The site SHALL build without the module and show a note in place of each demo. CI SHALL build the module and load the playground in Chromium.

#### Scenario: Use the calculator on the playground

- GIVEN the website built with the WebAssembly module
- WHEN a visitor clicks the 7 and multiply keys of the calculator demo, types 6 and presses Enter
- THEN the painted expression line shows `7 × 6 =`
- AND further typed keys chain on the result

#### Scenario: Use the counter and the to-do list

- GIVEN the website built with the WebAssembly module
- WHEN a visitor clicks the counter's increment and decrement buttons, and types a task into the to-do list and presses Enter
- THEN the painted count follows the clicks
- AND the new task and the done count appear in the to-do list

#### Scenario: Build the site without the module

- GIVEN a checkout without the WebAssembly toolchain
- WHEN the website is built
- THEN the build and its link check succeed
- AND each demo shows a note naming the command that adds the live demo
- AND opening the demo page directly reports that the module is missing
