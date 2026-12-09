"use strict";

const screen = document.querySelector("#screen");
const status = document.querySelector("#status");
// A page that runs the session itself (the WebAssembly demos) installs its own
// transport before loading this script; otherwise BrowserHost serves it over HTTP.
const transport = window.termiteTransport ?? httpTransport();
const cellWidth = 8;
const cellHeight = 16;
const keys = {
    ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right",
    Backspace: "backspace", Delete: "delete", Enter: "enter", Escape: "escape",
    Tab: "tab", Home: "home", End: "end", PageUp: "page_up", PageDown: "page_down",
};
const pointerButtons = ["left", "middle", "right"];
let connected = false;
let capabilities = {};
let sequence = 0;
let pending = Promise.resolve();
let queued = 0;
let heartbeat;
let resize;
let latestDimensions;
let primaryCapture = null;
const imageSources = new Map();
const encoder = new TextEncoder();
// Input methods attach only to an element that accepts text, so a visually
// hidden textarea sits on the focused field's caret (the frame's `caret`) and
// holds the keyboard focus while a field or editor is focused. Keys still
// bubble to the screen's handlers; composition and committed text are read
// from the textarea and sent as `compose` and `text` inputs.
const composer = document.createElement("textarea");
composer.className = "composer";
composer.tabIndex = -1;
composer.setAttribute("aria-hidden", "true");
for (const [name, value] of [["autocomplete", "off"], ["autocorrect", "off"], ["autocapitalize", "off"], ["spellcheck", "false"]]) {
    composer.setAttribute(name, value);
}
screen.append(composer);
let caret = null;
let composing = false;
let preedit = "";

// Screen readers get a keyed mirror of the semantic tree instead of the painted
// cells, which are hidden from them. #screen keeps keyboard focus and points at
// the focused mirror element with aria-activedescendant.
screen.setAttribute("role", "application");
screen.setAttribute("aria-roledescription", "terminal application");
if (!screen.hasAttribute("aria-label")) screen.setAttribute("aria-label", "Terminal screen");
const cells = document.createElement("div");
cells.className = "cells";
cells.setAttribute("aria-hidden", "true");
const mirror = document.createElement("div");
mirror.className = "a11y";
screen.replaceChildren(cells, mirror, composer);
const liveRegions = {polite: liveRegion("status", "polite"), assertive: liveRegion("alert", "assertive")};
const mirrorElements = new Map();
const mirrorAttributes = new WeakMap();
const mirrorLabels = new WeakMap();
// Range roles carry their value in aria-value*; text inputs as their content.
const rangeRoles = new Set(["progressbar", "meter", "slider", "scrollbar", "separator", "spinbutton"]);
const contentValueRoles = new Set(["textbox", "searchbox", "combobox"]);
const contentNameRoles = new Set(["text", "paragraph"]);
// Announcements reach the reader through the two live regions only.
const implicitlyLive = new Set(["log", "status", "alert", "timer", "marquee"]);
// What a reader's "press" on a mirror element asks for.
const selectRoles = new Set(["tab", "treeitem", "row", "gridcell"]);
const mediaQueries = {
    reducedMotion: matchMedia("(prefers-reduced-motion: reduce)"),
    moreContrast: matchMedia("(prefers-contrast: more)"),
    lessContrast: matchMedia("(prefers-contrast: less)"),
    forcedColors: matchMedia("(forced-colors: active)"),
};
let reportedPreferences;

function liveRegion(role, politeness) {
    const region = document.createElement("div");
    region.className = "a11y-live";
    region.setAttribute("role", role);
    region.setAttribute("aria-live", politeness);
    document.body.append(region);
    return region;
}

function preferences() {
    return {
        reduced_motion: mediaQueries.reducedMotion.matches,
        contrast: mediaQueries.moreContrast.matches ? "more" : mediaQueries.lessContrast.matches ? "less" : "no_preference",
        forced_colors: mediaQueries.forcedColors.matches,
    };
}

function reportPreferences() {
    const current = preferences();
    const text = JSON.stringify(current);
    if (text === reportedPreferences) return;
    reportedPreferences = text;
    enqueue({kind: "preferences", preferences: current});
}

// The ARIA attributes of one semantic node.
function nodeAttributes(node, ids) {
    const attributes = {};
    const set = (name, value) => {
        if (value !== undefined && value !== null) attributes[name] = String(value);
    };
    if (node.role === "none") set("role", "none");
    else if (node.role !== "text") set("role", node.role);
    if (!contentNameRoles.has(node.role)) set("aria-label", node.name);
    set("aria-roledescription", node.role_description);
    const value = node.value ?? {};
    const valueText = value.text ?? (value.now !== undefined ? String(value.now) : undefined);
    if (rangeRoles.has(node.role)) {
        set("aria-valuenow", value.now);
        set("aria-valuemin", value.min);
        set("aria-valuemax", value.max);
        set("aria-valuetext", value.text);
        set("aria-description", node.description);
    } else if (contentValueRoles.has(node.role)) {
        set("aria-description", node.description);
    } else {
        const description = [node.description, valueText].filter(Boolean).join(". ");
        set("aria-description", description || undefined);
    }
    const states = node.states ?? {};
    if (states.disabled) set("aria-disabled", true);
    set("aria-selected", states.selected);
    set("aria-expanded", states.expanded);
    set("aria-checked", states.checked);
    set("aria-pressed", states.pressed);
    if (states.read_only) set("aria-readonly", true);
    if (states.required) set("aria-required", true);
    if (states.invalid) set("aria-invalid", true);
    if (states.busy) set("aria-busy", true);
    if (states.modal) set("aria-modal", true);
    if (states.multiline) set("aria-multiline", true);
    if (states.multiselectable) set("aria-multiselectable", true);
    set("aria-level", node.level);
    if (node.position && node.role === "row") {
        set("aria-rowindex", node.position[0]);
    } else if (node.position) {
        set("aria-posinset", node.position[0]);
        set("aria-setsize", node.position[1]);
    }
    set("aria-orientation", node.orientation);
    if (implicitlyLive.has(node.role)) set("aria-live", "off");
    const relations = node.relations ?? {};
    const refer = (list) => {
        const known = (list ?? []).filter((id) => ids.has(id)).map((id) => "a11y-" + id);
        return known.length ? known.join(" ") : undefined;
    };
    set("aria-labelledby", refer(relations.labelled_by));
    set("aria-describedby", refer(relations.described_by));
    set("aria-controls", refer(relations.controls));
    return attributes;
}

function setAttributes(element, attributes) {
    for (const name of mirrorAttributes.get(element) ?? []) {
        if (!(name in attributes)) element.removeAttribute(name);
    }
    for (const [name, value] of Object.entries(attributes)) {
        if (element.getAttribute(name) !== value) element.setAttribute(name, value);
    }
    mirrorAttributes.set(element, Object.keys(attributes));
}

// The text a node shows as content: a text node's name, a text input's value.
function setContent(element, text) {
    let label = mirrorLabels.get(element);
    if (!text) {
        label?.remove();
        mirrorLabels.delete(element);
        return;
    }
    if (!label) {
        label = document.createTextNode("");
        mirrorLabels.set(element, label);
    }
    if (label.data !== text) label.data = text;
    if (element.firstChild !== label) element.insertBefore(label, element.firstChild);
}

// Reconcile the mirror with a new tree by node id, so unchanged elements keep
// their identity and the reader's position.
function renderAccessibility(tree) {
    const root = tree.nodes.find((node) => node.parent === null);
    if (!root) return;
    screen.setAttribute("aria-label", root.name || "Terminal screen");
    if (root.role === "dialog") {
        setAttributes(mirror, {"role": "dialog", "aria-modal": "true", "aria-label": root.name || "Dialog"});
    } else {
        setAttributes(mirror, {});
    }
    const ids = new Set(tree.nodes.map((node) => node.id));
    const attributes = new Map();
    for (const node of tree.nodes) {
        if (node === root) continue;
        attributes.set(node.id, nodeAttributes(node, ids));
    }
    // Grid rows give their table its row count.
    for (const node of tree.nodes) {
        if (node.role === "row" && node.position && attributes.has(node.parent)) {
            attributes.get(node.parent)["aria-rowcount"] = String(node.position[1]);
        }
    }
    const origins = new Map([[root.id, [root.bounds?.[0] ?? 0, root.bounds?.[1] ?? 0]]]);
    const placed = new Map();
    for (const node of tree.nodes) {
        if (node === root) continue;
        let element = mirrorElements.get(node.id);
        if (!element) {
            element = document.createElement("div");
            element.id = "a11y-" + node.id;
            element.dataset.node = node.id;
            mirrorElements.set(node.id, element);
        }
        const parent = node.parent === root.id ? mirror : mirrorElements.get(node.parent) ?? mirror;
        const origin = origins.get(node.parent) ?? [0, 0];
        if (node.bounds) {
            const [x, y, width, height] = node.bounds;
            origins.set(node.id, [x, y]);
            Object.assign(element.style, {
                left: (x - origin[0]) * cellWidth + "px", top: (y - origin[1]) * cellHeight + "px",
                width: width * cellWidth + "px", height: height * cellHeight + "px",
            });
        } else {
            origins.set(node.id, origin);
            Object.assign(element.style, {left: "0px", top: "0px", width: "", height: ""});
        }
        setAttributes(element, attributes.get(node.id));
        const value = node.value?.text ?? (node.value?.now !== undefined ? String(node.value.now) : "");
        setContent(element, contentNameRoles.has(node.role) ? node.name : contentValueRoles.has(node.role) ? value : "");
        const previous = placed.get(parent);
        const label = mirrorLabels.get(parent);
        const slot = previous ? previous.nextSibling : label && parent.firstChild === label ? label.nextSibling : parent.firstChild;
        if (slot !== element) parent.insertBefore(element, slot);
        placed.set(parent, element);
    }
    for (const [id, element] of mirrorElements) {
        if (!ids.has(id) || id === root.id) {
            element.remove();
            mirrorElements.delete(id);
        }
    }
    const active = tree.active && mirrorElements.get(tree.active);
    if (active) screen.setAttribute("aria-activedescendant", active.id);
    else screen.removeAttribute("aria-activedescendant");
}

// Clear and refill a live region so a repeated message is read again.
function announce(announcements) {
    for (const [politeness, region] of Object.entries(liveRegions)) {
        const messages = announcements.filter((announcement) => announcement.politeness === politeness);
        if (!messages.length) continue;
        region.replaceChildren(...messages.map((announcement) => {
            const line = document.createElement("p");
            line.textContent = announcement.text;
            return line;
        }));
    }
}

function accessibilityAction(key, action) {
    enqueue({kind: "accessibility_action", key, action});
}

function dimensions() {
    return {
        columns: Math.max(1, Math.min(240, Math.floor(screen.clientWidth / cellWidth))),
        rows: Math.max(1, Math.min(120, Math.floor(screen.clientHeight / cellHeight))),
    };
}

function position(element, column, row, width) {
    element.style.left = column * cellWidth + "px";
    element.style.top = row * cellHeight + "px";
    element.style.width = width * cellWidth + "px";
    element.style.height = cellHeight + "px";
}

function render(frame) {
    const result = document.createDocumentFragment();
    for (const [index, cell] of frame.cells.entries()) {
        if (!cell.width) continue;
        const span = document.createElement("span");
        position(span, index % frame.columns, Math.floor(index / frame.columns), cell.width);
        const attributes = cell.attributes;
        const foreground = attributes?.reverse ? cell.background : cell.foreground;
        const background = attributes?.reverse ? cell.foreground : cell.background;
        span.style.color = attributes?.dim ? `color-mix(in srgb, ${foreground} 65%, ${background})` : foreground;
        span.style.backgroundColor = background;
        span.style.fontWeight = cell.bold ? "bold" : "normal";
        if (attributes) {
            const glyph = document.createElement("i");
            glyph.className = "cell-glyph";
            glyph.textContent = cell.symbol;
            glyph.style.fontStyle = attributes.italic ? "italic" : "normal";
            glyph.style.visibility = attributes.hidden ? "hidden" : "visible";
            const lines = [];
            if (attributes.overline) lines.push("overline");
            if (attributes.strike) lines.push("line-through");
            glyph.style.textDecorationLine = lines.join(" ");
            if (attributes.underline !== "none") {
                const line = attributes.underline === "double" ? "3px double" : "1px solid";
                glyph.style.borderBottom = `${line} ${attributes.underline_color || "currentColor"}`;
            }
            if (attributes.blink !== "none" && !attributes.hidden) {
                glyph.classList.add(`blink-${attributes.blink}`);
            }
            span.append(glyph);
        } else {
            span.textContent = cell.symbol;
        }
        result.append(span);
    }
    for (const [id, source] of Object.entries(frame.image_sources ?? {})) imageSources.set(id, source);
    for (const image of frame.images ?? []) {
        // Clip the fitted image to its visible cells; input passes through.
        const layer = document.createElement("div");
        layer.className = "image-layer";
        layer.dataset.key = image.key;
        Object.assign(layer.style, {
            left: image.clip.x + "px", top: image.clip.y + "px",
            width: image.clip.width + "px", height: image.clip.height + "px",
        });
        const picture = document.createElement("img");
        picture.alt = image.alt;
        picture.src = imageSources.get(image.id) ?? "";
        Object.assign(picture.style, {
            left: image.rect.x - image.clip.x + "px", top: image.rect.y - image.clip.y + "px",
            width: image.rect.width + "px", height: image.rect.height + "px",
        });
        layer.append(picture);
        result.append(layer);
    }
    if (frame.cursor) {
        const caret = document.createElement("span");
        caret.className = "cursor";
        caret.setAttribute("aria-hidden", "true");
        position(caret, frame.cursor.column, frame.cursor.row, 1);
        result.append(caret);
    }
    // Replacement glyphs resume the document's blink phase.
    screen.style.setProperty("--blink-delay", `${-(document.timeline.currentTime ?? 0)}ms`);
    // Replace the cells; the textarea, which may hold the focus and a
    // composition, is a sibling and stays.
    cells.replaceChildren(result);
    caret = frame.caret ?? null;
    if (caret) position(composer, caret.column, caret.row, caret.width);
    screen.dataset.columns = frame.columns;
    screen.dataset.rows = frame.rows;
}

// Each transport answers a packet with the parsed frame response, throwing when
// the host refuses it, and says goodbye without waiting for an answer.
function httpTransport() {
    const token = location.hash.slice(1);
    history.replaceState(null, "", location.pathname);
    function request(message, keepalive = false) {
        return fetch("/session", {
            method: "POST",
            headers: {"Content-Type": "application/json", "X-Termite-Token": token},
            body: JSON.stringify({version: 1, message}),
            keepalive,
        });
    }
    return {
        unavailable: token ? null : "Open the session URL printed by Termite.",
        async send(message) {
            const response = await request(message);
            if (!response.ok) throw new Error("Session request failed (" + response.status + ")");
            return response.json();
        },
        disconnect() {
            void request({kind: "disconnect"}, true).catch(() => {});
        },
    };
}

function seal(message) {
    connected = false;
    clearInterval(heartbeat);
    status.hidden = false;
    status.textContent = message;
}

async function send(message) {
    const payload = await transport.send(message);
    if (payload.version !== 1 || payload.sequence !== sequence + 1) {
        throw new Error("Unexpected terminal frame sequence");
    }
    sequence = payload.sequence;
    capabilities = payload.input;
    if (payload.frame) render(payload.frame);
    followCaret();
    if (payload.accessibility) renderAccessibility(payload.accessibility);
    if (payload.announcements) announce(payload.announcements);
    // The painter's blink follows the session's flag as well as the media query.
    screen.classList.toggle("reduced-motion", payload.reduced_motion === true);
    screen.style.cursor = payload.pointer || "";
    if (typeof payload.clipboard === "string") exportClipboard(payload.clipboard);
    screen.dispatchEvent(new CustomEvent("termite:frame", {detail: payload}));
}

// The host only sends text copied while handling a key press or pointer button,
// so the write runs within that gesture's transient activation.
function exportClipboard(text) {
    const written = navigator.clipboard?.writeText(text) ?? Promise.reject(new Error("clipboard unavailable"));
    written.then(() => true, () => false).then((ok) => {
        screen.dispatchEvent(new CustomEvent("termite:clipboard", {detail: {text, written: ok}}));
    });
}

function enqueue(message) {
    if (!connected || queued >= 64) return;
    queued += 1;
    pending = pending.then(async () => {
        if (connected) await send(message);
    }).catch((error) => seal(error.message)).finally(() => {
        queued -= 1;
    });
}

function input(event, outside = false) {
    enqueue({kind: "input", input: event, ...(outside ? {outside_viewport: true} : {})});
}

function modifiers(event) {
    return {shift: event.shiftKey, control: event.ctrlKey, alt: event.altKey, super_key: event.metaKey};
}

// Move the keyboard focus between the screen and the textarea as a field or
// editor gains or loses focus, unless the page put the focus elsewhere or an
// input method is composing (moving the focus would end its composition).
function followCaret() {
    if (composing) return;
    const active = document.activeElement;
    if (caret && active === screen) composer.focus({preventScroll: true});
    else if (!caret && active === composer) screen.focus({preventScroll: true});
}

// A `key` value that types text of several scalars, such as a flag, an emoji
// with a modifier or a decomposed letter; named keys ("Shift", "F1") are ASCII
// words that start with a capital letter.
function typesText(key) {
    return [...key].length > 1 && !/^[A-Z][A-Za-z0-9]*$/.test(key);
}

function sendText(text) {
    const message = {kind: "text", text};
    if (text && encoder.encode(JSON.stringify(message)).length <= 130_000) input(message);
}

function keyEvent(event) {
    if (!connected) return;
    // The input method owns keys while it composes ("Process" keys and the
    // isComposing flag); a dead key's result arrives as a composition or text.
    if (event.isComposing || composing || event.key === "Process" || event.key === "Dead") return;
    if (capabilities.paste && (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "v") return;
    let key = keys[event.key];
    if (!key && /^F[1-9][0-9]?$/.test(event.key)) key = {function: Number(event.key.slice(1))};
    if (!key && [...event.key].length === 1) key = {character: event.key};
    if (!key && typesText(event.key) && !event.ctrlKey && !event.metaKey && !event.altKey) {
        if (event.type === "keydown") {
            event.preventDefault();
            sendText(event.key);
        }
        return;
    }
    if (!key) return;
    if (event.type === "keyup" && !capabilities.key_phases) return;
    event.preventDefault();
    const phase = event.type === "keyup" ? "release" : event.repeat ? "repeat" : "press";
    input({kind: "key", key, phase, modifiers: modifiers(event)});
}

function pointer(event, gesture, forceOutside = false) {
    if (!connected || !capabilities.mouse) return false;
    const bounds = screen.getBoundingClientRect();
    const column = Math.floor((event.clientX - bounds.left) / cellWidth);
    const row = Math.floor((event.clientY - bounds.top) / cellHeight);
    const outside = forceOutside || column < 0 || row < 0 ||
        column >= Number(screen.dataset.columns) || row >= Number(screen.dataset.rows);
    if (outside && gesture !== "move" && !gesture.drag && !gesture.up) return false;
    const coordinate = (value) => Math.min(65535, Math.max(0, value));
    input({
        kind: "pointer", column: coordinate(column), row: coordinate(row),
        pointer: gesture, modifiers: modifiers(event),
    }, outside);
    return true;
}

function endPrimaryCapture(event) {
    if (primaryCapture !== event.pointerId) return;
    primaryCapture = null;
    pointer(event, {up: "left"}, true);
}

// A reader's "press" on a mirror element arrives as a click on it; pointer
// clicks never reach the mirror, which ignores pointer events.
mirror.addEventListener("click", (event) => {
    const node = event.target.closest?.("[data-node]");
    if (!node || !connected) return;
    event.preventDefault();
    accessibilityAction(node.dataset.node, selectRoles.has(node.getAttribute("role")) ? "select" : "activate");
});
// Pages and tests can ask for any action on a node.
screen.addEventListener("termite:accessibility-action", (event) => {
    if (connected) accessibilityAction(event.detail.key, event.detail.action);
});
for (const query of Object.values(mediaQueries)) {
    query.addEventListener("change", () => {
        if (connected) reportPreferences();
    });
}
screen.addEventListener("keydown", keyEvent);
screen.addEventListener("keyup", keyEvent);
screen.addEventListener("pointerdown", (event) => {
    screen.focus();
    const button = pointerButtons[event.button];
    if (button && pointer(event, {down: button}) && button === "left") {
        screen.setPointerCapture(event.pointerId);
        primaryCapture = event.pointerId;
    }
});
screen.addEventListener("pointerup", (event) => {
    if (event.button === 0 && primaryCapture === event.pointerId) primaryCapture = null;
    if (pointerButtons[event.button]) pointer(event, {up: pointerButtons[event.button]});
});
screen.addEventListener("pointercancel", endPrimaryCapture);
screen.addEventListener("lostpointercapture", endPrimaryCapture);
screen.addEventListener("pointerleave", (event) => {
    if (!screen.hasPointerCapture(event.pointerId)) pointer(event, "move", true);
});
screen.addEventListener("pointermove", (event) => {
    const button = event.buttons & 1 ? "left" : event.buttons & 2 ? "right" : event.buttons & 4 ? "middle" : null;
    pointer(event, button ? {drag: button} : "move");
});
screen.addEventListener("wheel", (event) => {
    pointer(event, {wheel: {x: Math.sign(event.deltaX), y: Math.sign(event.deltaY)}});
}, {passive: true});
screen.addEventListener("paste", (event) => {
    if (!capabilities.paste) return;
    event.preventDefault();
    const text = event.clipboardData.getData("text/plain");
    const message = {kind: "paste", text};
    if (new TextEncoder().encode(JSON.stringify(message)).length <= 130_000) input(message);
});
// Focus moving between the screen and its textarea stays inside the terminal.
screen.addEventListener("focusin", (event) => {
    if (capabilities.focus && !screen.contains(event.relatedTarget)) input({kind: "terminal_focus", focused: true});
});
screen.addEventListener("focusout", (event) => {
    if (capabilities.focus && !screen.contains(event.relatedTarget)) input({kind: "terminal_focus", focused: false});
});
composer.addEventListener("compositionstart", () => {
    composing = true;
    preedit = "";
    input({kind: "compose", phase: "start"});
});
composer.addEventListener("compositionupdate", (event) => {
    composing = true;
    preedit = event.data ?? "";
    input({kind: "compose", phase: "update", text: preedit});
});
// The textarea's selection inside the composition is the preedit caret; it is
// known only after the textarea updates, so a caret before the end follows as
// a second update, as a UTF-8 byte offset.
composer.addEventListener("input", (event) => {
    if (!composing || !event.isComposing) return;
    const at = composer.selectionStart;
    if (composer.value === preedit && at < preedit.length) {
        input({kind: "compose", phase: "update", text: preedit, caret: encoder.encode(preedit.slice(0, at)).length});
    }
});
composer.addEventListener("compositionend", (event) => {
    composing = false;
    preedit = "";
    // An empty commit ends the composition without text (the input method cancelled it).
    input({kind: "compose", phase: "commit", text: event.data ?? ""});
    composer.value = "";
    followCaret();
});
// A browser that drops the focus without ending the composition leaves no
// preedit behind.
composer.addEventListener("blur", () => {
    if (!composing) return;
    composing = false;
    preedit = "";
    composer.value = "";
    input({kind: "compose", phase: "cancel"});
});
// Text that no key press carried: an input method or dead key outside a
// composition, the emoji picker, dictation or a replacement.
composer.addEventListener("beforeinput", (event) => {
    if (event.isComposing || event.inputType === "insertCompositionText") return;
    event.preventDefault();
    if (!connected) return;
    if (event.inputType === "insertText" || event.inputType === "insertReplacementText") {
        sendText(event.data ?? event.dataTransfer?.getData("text/plain") ?? "");
    } else if (event.inputType === "insertLineBreak" || event.inputType === "insertParagraph") {
        input({kind: "key", key: "enter", phase: "press"});
    } else if (event.inputType === "deleteContentBackward") {
        input({kind: "key", key: "backspace", phase: "press"});
    } else if (event.inputType === "deleteContentForward") {
        input({kind: "key", key: "delete", phase: "press"});
    }
});
window.addEventListener("resize", () => {
    clearTimeout(resize);
    resize = setTimeout(() => {
        const size = dimensions();
        if (!latestDimensions || size.columns !== latestDimensions.columns || size.rows !== latestDimensions.rows) {
            latestDimensions = size;
            input({kind: "resize", ...size});
        }
    }, 20);
});
window.addEventListener("pagehide", () => {
    if (connected) transport.disconnect();
    connected = false;
});

async function connect() {
    if (transport.unavailable) return seal(transport.unavailable);
    latestDimensions = dimensions();
    const input = {mouse: true, paste: true, focus: true, key_phases: true};
    const current = preferences();
    reportedPreferences = JSON.stringify(current);
    const accessibility = transport.accessibility !== false;
    await send({kind: "connect", input, accessibility, preferences: current, ...latestDimensions});
    connected = true;
    // Embedded demos wait for a click instead of taking focus from their page.
    if (transport.autofocus !== false) screen.focus();
    heartbeat = setInterval(() => {
        if (!queued) enqueue({kind: "refresh"});
    }, 120);
}

void connect().catch((error) => seal(error.message));
