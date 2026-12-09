"use strict";

// The token travels in the URL fragment, which the browser never sends.
const token = location.hash.slice(1);
history.replaceState(null, "", location.pathname);

const $ = (selector) => document.querySelector(selector);
const tree = $("#tree");
const styleView = $("#style");
const widgetView = $("#widget-state");
const css = $("#css");
const diagnostic = $("#diagnostic");
const eventList = $("#events");
const eventFilter = $("#event-filter");
const statusView = $("#status");
const timingRows = $("#timings tbody");
const timingSummary = $("#timing-summary");
const inspectMode = $("#inspect-mode");
const contrastOverlay = $("#contrast-overlay");
const contrastLevel = $("#contrast-level");
const contrastSummary = $("#contrast-summary");
const contrastRows = $("#contrast-findings tbody");
const a11yTree = $("#a11y-tree");
const a11yText = $("#a11y-text");
const tabs = [$("#components-tab"), $("#accessibility-tab")];

let selected = null;
let lastEvent = 0;
let events = [];
let cssEdited = false;
let busy = false;

async function call(op, fields = {}) {
    const response = await fetch("/api", {
        method: "POST",
        headers: {"Content-Type": "application/json", "X-Termite-Token": token},
        body: JSON.stringify({op, ...fields}),
    });
    if (!response.ok) throw new Error(await response.text());
    const reply = await response.json();
    if ("error" in reply) throw new Error(reply.error);
    return reply.ok;
}

function element(tag, text, className) {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    if (className) node.className = className;
    return node;
}

function describe(node) {
    let label = node.kind;
    if (node.id) label += "#" + node.id;
    for (const name of node.classes) label += "." + name;
    return label + " " + node.key;
}

function renderTree(nodes) {
    const items = nodes.map((node) => {
        const item = element("li");
        item.setAttribute("role", "treeitem");
        const button = element("button");
        button.type = "button";
        button.dataset.key = node.key;
        button.style.paddingLeft = 4 + node.depth * 14 + "px";
        button.setAttribute("aria-selected", String(node.key === selected));
        button.append(element("span", describe(node), "name"));
        const bounds = node.bounds ? ` [${node.bounds.join(", ")}]` : " (hidden)";
        button.append(element("span", bounds, "bounds"));
        button.addEventListener("click", () => void select(node.key));
        item.append(button);
        return item;
    });
    tree.replaceChildren(...items);
}

function states(node) {
    const words = [];
    for (const [state, value] of Object.entries(node.states || {})) {
        if (value === true) words.push(state);
        else if (value === false && ["selected", "expanded", "checked", "pressed"].includes(state)) words.push("not " + state);
        else if (typeof value === "string") words.push(`${state}=${value}`);
    }
    if (node.position) words.push(`${node.position[0]} of ${node.position[1]}`);
    if (node.level) words.push(`level ${node.level}`);
    if (node.live) words.push(`live ${node.live}`);
    return words;
}

function renderAccessibility(reply) {
    const items = reply.nodes.map((node) => {
        const item = element("li");
        item.setAttribute("role", "treeitem");
        item.dataset.id = node.id;
        if (node.key !== undefined) item.dataset.key = node.key;
        const button = element("button");
        button.type = "button";
        button.style.paddingLeft = 4 + node.depth * 14 + "px";
        button.setAttribute("aria-selected", String(node.key !== undefined && node.key === selected));
        button.append(element("span", node.role_description || node.role, "role"));
        if (node.name) button.append(" " + node.name);
        if (node.value && node.value.text !== undefined && node.value.text !== node.name) {
            button.append(", " + node.value.text);
        }
        const words = states(node);
        if (words.length) button.append(element("span", " (" + words.join(", ") + ")", "states"));
        if (node.key !== undefined) button.addEventListener("click", () => void select(node.key));
        item.append(button);
        return item;
    });
    a11yTree.replaceChildren(...items);
}

function showTab(index) {
    tabs.forEach((tab, position) => {
        tab.setAttribute("aria-selected", String(position === index));
        tab.tabIndex = position === index ? 0 : -1;
        $("#" + tab.getAttribute("aria-controls")).hidden = position !== index;
    });
    void poll();
}

function swatch(color) {
    const box = element("span", undefined, "swatch");
    box.style.backgroundColor = color;
    return box;
}

function renderStyle(style) {
    const parts = [];
    const heading = element("p", undefined, "mono");
    heading.textContent = describe(style) + (style.inline ? " (inline style)" : "");
    parts.push(heading);
    if (!style.rules.length) parts.push(element("p", "No stylesheet rule matches this component.", "hint"));
    for (const rule of [...style.rules].reverse()) {
        const block = element("div", undefined, "rule");
        block.dataset.selector = rule.selector;
        const title = element("div", undefined, "mono");
        title.append(element("span", rule.selector, "selector"));
        title.append(element("span", `  specificity (${rule.specificity.join(", ")}) · rule ${rule.index + 1}`, "hint"));
        block.append(title);
        for (const declaration of rule.declarations) {
            const line = element("div", undefined, "mono declaration" + (declaration.applied ? "" : " overridden"));
            line.textContent = `${declaration.property}: ${declaration.value}${declaration.important ? " !important" : ""};`;
            block.append(line);
        }
        parts.push(block);
    }
    if (style.values.length) {
        parts.push(element("h2", "Final values"));
        const table = element("table");
        table.id = "final-values";
        for (const value of style.values) {
            const row = element("tr");
            row.dataset.property = value.property;
            row.append(element("td", value.property, "mono"));
            row.append(element("td", value.value + (value.important ? " !important" : ""), "mono value"));
            row.append(element("td", value.selector, "mono hint"));
            table.append(row);
        }
        parts.push(table);
    }
    if (style.cell) {
        const cell = style.cell;
        const painted = element("p", undefined, "mono");
        painted.id = "painted-cell";
        painted.append(`Painted cell (${cell.column}, ${cell.row}) "${cell.symbol}": `);
        painted.append(swatch(cell.foreground_css), cell.foreground_css + " on ");
        painted.append(swatch(cell.background_css), cell.background_css + (cell.bold ? ", bold" : ""));
        parts.push(painted);
    }
    styleView.replaceChildren(...parts);
}

async function refreshSelection() {
    if (selected === null) return;
    try {
        renderStyle(await call("devtools_style", {key: selected}));
    } catch (error) {
        styleView.replaceChildren(element("p", error.message, "hint"));
    }
    try {
        widgetView.textContent = JSON.stringify(await call("widget_state", {key: selected}), null, 2);
        widgetView.classList.remove("hint");
    } catch {
        widgetView.textContent = "This component is not a widget.";
        widgetView.classList.add("hint");
    }
}

async function select(key) {
    selected = key;
    for (const button of tree.querySelectorAll("button")) {
        button.setAttribute("aria-selected", String(Number(button.dataset.key) === key));
    }
    for (const item of a11yTree.querySelectorAll("li")) {
        item.firstChild.setAttribute("aria-selected", String(Number(item.dataset.key) === key));
    }
    await call("devtools_select", {key});
    await refreshSelection();
}

function eventText(event) {
    return JSON.stringify(event.detail);
}

function renderEvents() {
    const kinds = new Set([...document.querySelectorAll("#event-kinds input[type=checkbox]:checked")]
        .map((box) => box.value));
    const text = eventFilter.value.trim().toLowerCase();
    const shown = events.filter((event) => kinds.has(event.kind)
        && (!text || (event.kind + " " + eventText(event)).toLowerCase().includes(text)));
    eventList.replaceChildren(...shown.slice(-200).reverse().map((event) => {
        const item = element("li");
        item.dataset.kind = event.kind;
        item.append(element("span", event.kind, "kind"));
        const key = event.key === null ? "" : ` key ${event.key}`;
        item.append(`#${event.sequence} ${event.time_ms} ms${key} ${eventText(event)}`);
        return item;
    }));
}

function renderTimings(frames) {
    if (!frames.length) return;
    const recent = frames.slice(-12).reverse();
    timingRows.replaceChildren(...recent.map((frame) => {
        const row = element("tr");
        row.append(element("td", String(frame.sequence)), element("td", frame.pass),
            element("td", String(frame.render_us)),
            element("td", frame.flush_us === null ? "—" : String(frame.flush_us)));
        return row;
    }));
    const drawn = frames.filter((frame) => frame.pass !== "cached");
    const average = drawn.length
        ? Math.round(drawn.reduce((sum, frame) => sum + frame.render_us, 0) / drawn.length) : 0;
    timingSummary.textContent = `${frames.at(-1).sequence} frames, ${drawn.length} of the last ${frames.length} re-rendered, average render ${average} µs`;
    timingSummary.classList.remove("hint");
}

// Colors use the scene protocol encoding: 0 is the terminal default, 1 and 2
// are named white and cyan, 0x1NN is indexed NN, and 0x01RRGGBB is RGB.
function colorName(code) {
    if (code === 0) return "default";
    if (code === 1) return "white";
    if (code === 2) return "cyan";
    if (code >= 0x100 && code <= 0x1ff) return "index " + (code & 0xff);
    return "#" + (code & 0xffffff).toString(16).padStart(6, "0");
}

function renderContrast(audit) {
    contrastRows.replaceChildren(...audit.findings.map((finding) => {
        const row = element("tr");
        row.dataset.key = finding.key ?? "";
        const colors = element("td", undefined, "mono");
        for (const [code, suffix] of [[finding.foreground, " on "], [finding.background, ""]]) {
            const name = colorName(code);
            if (name.startsWith("#")) colors.append(swatch(name));
            colors.append(name + suffix);
        }
        row.append(element("td", finding.key === null ? "—" : String(finding.key), "mono"),
            element("td", finding.text), colors,
            element("td", finding.ratio.toFixed(2) + ":1", "mono ratio"));
        return row;
    }));
    const level = audit.level.toUpperCase();
    const unknown = audit.unknown.length
        ? `; ${audit.unknown.length} use terminal palette colors and cannot be measured` : "";
    contrastSummary.textContent = audit.findings.length
        ? `${audit.findings.length} text runs below ${level}${unknown}`
        : `No text below ${level}${unknown}`;
    contrastSummary.classList.toggle("hint", !audit.findings.length);
}

async function refreshContrast() {
    if (!contrastOverlay.checked) return;
    renderContrast(await call("contrast_audit", {level: contrastLevel.value}));
}

async function setContrastOverlay() {
    const level = contrastOverlay.checked ? contrastLevel.value : null;
    await call("devtools_contrast_overlay", {level});
    if (level === null) {
        contrastRows.replaceChildren();
        contrastSummary.textContent = "Turn on the overlay to audit the frame.";
        contrastSummary.classList.add("hint");
    } else {
        await refreshContrast();
    }
}

async function loadStylesheet() {
    css.value = (await call("devtools_stylesheet")).css;
    cssEdited = false;
}

async function poll() {
    if (busy) return;
    busy = true;
    try {
        const status = await call("devtools_status");
        inspectMode.checked = status.inspect_mode;
        contrastOverlay.checked = status.contrast_overlay !== null;
        if (status.contrast_overlay !== null) contrastLevel.value = status.contrast_overlay;
        if (status.selected !== selected && status.selected !== null) {
            // A click in terminal inspect mode selects a component here too.
            selected = status.selected;
            await refreshSelection();
        }
        renderTree(await call("devtools_tree").then((reply) => reply.nodes));
        if (!$("#accessibility-view").hidden) {
            renderAccessibility(await call("accessibility_tree"));
            a11yText.textContent = (await call("accessibility_text")).text;
            a11yText.classList.remove("hint");
        }
        const reply = await call("devtools_events", {since: lastEvent});
        if (reply.events.length) {
            events.push(...reply.events);
            events = events.slice(-1000);
            lastEvent = reply.events.at(-1).sequence;
            renderEvents();
        }
        renderTimings((await call("devtools_timings")).frames);
        await refreshContrast();
        if (selected !== null) await refreshSelection();
        statusView.textContent = "Connected";
        statusView.classList.remove("error");
    } catch (error) {
        statusView.textContent = "Disconnected: " + error.message;
        statusView.classList.add("error");
    } finally {
        busy = false;
    }
}

$("#apply").addEventListener("click", async () => {
    try {
        const result = await call("devtools_apply_stylesheet", {css: css.value});
        cssEdited = false;
        if (result.applied) {
            diagnostic.textContent = "Applied";
            diagnostic.classList.remove("error");
        } else {
            const where = result.diagnostic.line ? ` (line ${result.diagnostic.line}, column ${result.diagnostic.column})` : "";
            diagnostic.textContent = result.diagnostic.message + where;
            diagnostic.classList.add("error");
        }
        await refreshSelection();
    } catch (error) {
        diagnostic.textContent = error.message;
        diagnostic.classList.add("error");
    }
});
$("#revert").addEventListener("click", () => void loadStylesheet());
css.addEventListener("input", () => { cssEdited = true; });
inspectMode.addEventListener("change", () => void call("devtools_inspect_mode", {enabled: inspectMode.checked}));
contrastOverlay.addEventListener("change", () => void setContrastOverlay());
contrastLevel.addEventListener("change", () => void setContrastOverlay());
$("#clear-selection").addEventListener("click", async () => {
    selected = null;
    await call("devtools_select", {key: null});
    styleView.replaceChildren(element("p", "Select a component to see the rules that style it.", "hint"));
    widgetView.textContent = "No widget selected.";
});
eventFilter.addEventListener("input", renderEvents);
tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => showTab(index));
    tab.addEventListener("keydown", (event) => {
        if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
        const next = (index + (event.key === "ArrowRight" ? 1 : tabs.length - 1)) % tabs.length;
        tabs[next].focus();
        showTab(next);
    });
});
for (const box of document.querySelectorAll("#event-kinds input[type=checkbox]")) {
    box.addEventListener("change", renderEvents);
}

async function start() {
    if (!token) {
        statusView.textContent = "Open the inspector URL that Termite reports, including its token.";
        return;
    }
    await loadStylesheet();
    await poll();
    setInterval(() => {
        if (!cssEdited && document.activeElement !== css) void call("devtools_stylesheet").then((reply) => {
            if (!cssEdited && document.activeElement !== css) css.value = reply.css;
        }).catch(() => {});
        void poll();
    }, 400);
}

void start().catch((error) => {
    statusView.textContent = error.message;
    statusView.classList.add("error");
});
