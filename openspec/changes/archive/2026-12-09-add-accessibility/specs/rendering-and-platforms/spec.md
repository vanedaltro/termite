## ADDED Requirements

### Requirement: Browser accessibility protocol
When a browser or WebAssembly page connects with accessibility enabled, the host SHALL send the semantic tree in the frame response whenever it changes, and pending announcements with every response. Pages that do not enable accessibility SHALL receive unchanged responses.

#### Scenario: Unchanged responses without accessibility
- GIVEN a page that connects without enabling accessibility
- WHEN frames are exchanged
- THEN the responses SHALL contain no accessibility tree or announcements and SHALL match the responses before this change

### Requirement: Browser accessible mirror
The painter SHALL hide painted cells from assistive technology and keep a visually hidden DOM mirror with one element per semantic node carrying its ARIA role, name, description, value and states, positioned over the node's cell bounds without intercepting pointer input and reconciled by key. It SHALL expose the focused node with `aria-activedescendant` on the focused screen element and write announcements into polite and assertive live regions.

#### Scenario: Chromium sees roles and names
- GIVEN the widget gallery served over the browser transport with accessibility enabled, opened in Chromium
- WHEN the page's accessibility tree is queried by role
- THEN a checkbox, a combobox, a tab list with a selected tab and a button SHALL be found with their labels as names
- AND no painted cell glyph SHALL appear in the accessibility tree

#### Scenario: Focus follows the app
- GIVEN the gallery with accessibility enabled and the first control focused
- WHEN Tab is pressed in the page
- THEN the screen element's `aria-activedescendant` SHALL name the mirror element of the newly focused control

#### Scenario: Notifications reach the live region
- GIVEN the gallery with accessibility enabled
- WHEN the app shows an information notification
- THEN the polite live region SHALL contain the announcement text

#### Scenario: The WebAssembly demos get the mirror
- GIVEN the website playground's counter demo
- WHEN it is opened in Chromium
- THEN its increment button SHALL be found by role `button` and its name

### Requirement: Accessibility actions from the page
The browser frame protocol SHALL accept an `accessibility_action` input packet with a node key and an action (`focus`, `activate`, `increment`, `decrement`, `expand`, `collapse` or `select`) and SHALL route it through the session's existing focus, activation and key handling. An action for a key that is not in the current semantic tree SHALL be ignored without error.

#### Scenario: Activating a button from assistive technology
- GIVEN the counter demo with accessibility enabled
- WHEN the page sends `accessibility_action` with the increment button's key and `activate`
- THEN the count SHALL increase by one, as for a key press on the focused button

### Requirement: Host accessibility preferences
The browser painter SHALL report the page's `prefers-reduced-motion`, `prefers-contrast` and `forced-colors` media queries in its connect packet and when they change, and the session SHALL expose them as host preferences. A session SHALL apply them only when the application opted in to following host preferences. The painter's blink animation SHALL stop when either the operating system or the session requests reduced motion.

#### Scenario: Reduced motion from the page
- GIVEN an app that follows host preferences, opened in Chromium emulating `prefers-reduced-motion: reduce`
- WHEN the page connects
- THEN the session's reduced-motion state SHALL be true

#### Scenario: Session flag stops browser blink
- GIVEN a page whose operating system does not request reduced motion, showing blinking text
- WHEN the session enables reduced motion
- THEN the painter SHALL show the text steadily
