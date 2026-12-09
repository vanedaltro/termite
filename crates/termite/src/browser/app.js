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
    // Replace the cells but keep the textarea, which may hold the focus and a composition.
    const cells = document.createRange();
    cells.setStart(screen, 0);
    cells.setEndBefore(composer);
    cells.deleteContents();
    screen.insertBefore(result, composer);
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
    await send({kind: "connect", input, ...latestDimensions});
    connected = true;
    // Embedded demos wait for a click instead of taking focus from their page.
    if (transport.autofocus !== false) screen.focus();
    heartbeat = setInterval(() => {
        if (!queued) enqueue({kind: "refresh"});
    }, 120);
}

void connect().catch((error) => seal(error.message));
