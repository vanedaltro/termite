"use strict";

// Run the examples in xterm.js, a real VT emulator, inside Chromium.
//
// Usage: node tests/verify_xterm_js.cjs EXAMPLES_DIR [--chromium-single-process] [--screenshots DIR]
//
// Each example runs in a pseudo-terminal (`tests/verify_real_terminals.py
// bridge`); its output is written into an xterm.js terminal in a page, and
// xterm.js's replies go back to the PTY: keys typed with Playwright, a
// bracketed paste through `term.paste`, mouse reports xterm.js encodes from a
// real Chromium click, and resizes. The screen is read from xterm.js's buffer.
// Checks the quick start, the gallery, the image cell fallback and the
// system monitor. Needs Playwright with Chromium and @xterm/xterm 5 on
// NODE_PATH.

const assert = require("node:assert/strict");
const {spawn} = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const BRIDGE = path.join(__dirname, "verify_real_terminals.py");
const DEADLINE_MS = 30_000;

// The session whose PTY receives xterm.js's replies.
let current = null;

class Session {
    // Open a fresh xterm.js terminal, then start the example in a PTY of the same size.
    static async start(page, examples, name, columns, rows) {
        await page.evaluate(([c, r]) => window.openTerminal(c, r), [columns, rows]);
        const session = new Session();
        session.page = page;
        session.raw = Buffer.alloc(0);
        session.writes = Promise.resolve();
        session.child = spawn("python3", [BRIDGE, "bridge", String(columns), String(rows), "--",
            path.join(examples, name)], {stdio: ["pipe", "pipe", "inherit"]});
        session.exited = new Promise((resolve) => session.child.on("exit", (code) => resolve(code)));
        session.child.stdout.on("data", (chunk) => {
            session.raw = Buffer.concat([session.raw, chunk]);
            const data = chunk.toString("base64");
            session.writes = session.writes.then(() => page.evaluate((b64) => window.feed(b64), data));
        });
        current = session;
        return session;
    }

    send(message) {
        this.child.stdin.write(JSON.stringify(message) + "\n");
    }

    async screen() {
        await this.writes;
        return this.page.evaluate(() => window.screenLines());
    }

    async waitFor(predicate, label) {
        const deadline = Date.now() + DEADLINE_MS;
        for (;;) {
            const lines = await this.screen();
            if (predicate(lines.join("\n"), lines)) return lines;
            if (Date.now() > deadline) {
                throw new Error(`timed out waiting for ${label}:\n${lines.join("\n")}`);
            }
            await new Promise((resolve) => setTimeout(resolve, 50)); // allow-sleep: poll interval
        }
    }

    waitText(text) {
        return this.waitFor((screen) => screen.includes(text), JSON.stringify(text));
    }

    async press(key) {
        await this.page.keyboard.press(key);
    }

    async modes() {
        await this.writes;
        return this.page.evaluate(() => window.terminalModes());
    }

    // A left click at the centre of a zero-based cell, through Chromium.
    async click(column, row) {
        const box = await this.page.evaluate(() => window.cellBox());
        await this.page.mouse.click(box.x + (column + 0.5) * box.width, box.y + (row + 0.5) * box.height);
    }

    async resize(columns, rows) {
        await this.page.evaluate(([c, r]) => window.term.resize(c, r), [columns, rows]);
        this.send({resize: [columns, rows]});
    }

    async exit() {
        const deadline = (_, reject) => setTimeout(() => reject(new Error("example did not exit")), DEADLINE_MS); // allow-sleep: a deadline, not a wait
        const code = await Promise.race([this.exited, new Promise(deadline)]);
        await this.writes;
        assert.equal(code, 0, "the example exits with status 0 and restores the terminal attributes");
    }
}

function locate(lines, text) {
    for (let row = 0; row < lines.length; row++) {
        const column = lines[row].indexOf(text);
        if (column >= 0) return [column, row];
    }
    throw new Error(`${text} not on screen:\n${lines.join("\n")}`);
}

const count = (text, test) => Array.from(text).filter(test).length;

async function quickstart(page, examples) {
    const session = await Session.start(page, examples, "quickstart", 50, 10);
    await session.waitText("Count: 0");
    assert.equal((await session.modes()).alternateScreen, true);
    await session.press("Tab");
    await session.press("Enter");
    await session.waitText("Count: 1");
    await session.press("Control+C");
    await session.exit();
    assert.equal((await session.modes()).alternateScreen, false);
    console.log("xterm.js quickstart: rendered, Tab and Enter, Ctrl+C exit, normal screen restored");
}

async function gallery(page, examples, screenshots) {
    const session = await Session.start(page, examples, "gallery", 100, 30);
    await session.waitText("Termite Gallery");
    const modes = await session.modes();
    assert.equal(modes.bracketedPaste, true, "bracketed paste requested");
    assert.notEqual(modes.mouse, "none", "mouse tracking requested");
    await session.press("ArrowRight");
    await session.waitText("Editable field");
    await session.press("Tab");
    await page.evaluate(() => window.term.paste("XTERM_PASTE"));
    await session.waitText("XTERM_PASTE");
    await session.press("Enter");
    await session.waitText("Submitted XTERM_PASTE");
    const [column, row] = locate(await session.screen(), "Controls");
    await session.click(column + 1, row);
    await session.waitText("Enable alerts");
    if (screenshots) await page.screenshot({path: path.join(screenshots, "xterm-js-gallery.png")});
    await session.resize(72, 22);
    await session.waitFor((screen, lines) => {
        const footer = lines.find((line) => line.startsWith("Escape Exit"));
        return lines.length === 22 && footer && footer.trimEnd().length <= 72 && screen.includes("Enable alerts");
    }, "a 72x22 relayout");
    await session.press("F4");
    await session.waitText("February 2024");
    await session.press("Escape");
    await session.exit();
    const after = await session.modes();
    assert.equal(after.mouse, "none", "mouse tracking released");
    assert.equal(after.bracketedPaste, false, "bracketed paste released");
    assert.equal(after.alternateScreen, false);
    console.log("xterm.js gallery: modes, keys, bracketed paste, mouse click, resize, F4, Escape exit and restoration");
}

async function imageFallback(page, examples, screenshots) {
    const session = await Session.start(page, examples, "image_viewer", 60, 20);
    await session.waitText("· cells");
    await session.waitFor((screen) => count(screen, (c) => c === "▀" || c === "▄") > 100, "half-block cells");
    if (screenshots) await page.screenshot({path: path.join(screenshots, "xterm-js-image-fallback.png")});
    await session.press("c");
    await session.waitText("(quadrant)");
    await session.press("c");
    await session.waitText("(braille)");
    await session.waitFor((screen) => count(screen, (c) => c.codePointAt(0) > 0x2800 && c.codePointAt(0) <= 0x28ff) > 100,
        "braille cells");
    await session.press("q");
    await session.exit();
    const raw = session.raw.toString("latin1");
    assert.ok(!raw.includes("\x1b_G"), "no Kitty graphics sequence reaches a cell terminal");
    assert.ok(!raw.includes("\x1b]1337;"), "no iTerm2 image sequence reaches a cell terminal");
    assert.ok(!raw.includes("\x1bPq"), "no Sixel sequence reaches a cell terminal");
    console.log("xterm.js image fallback: cells detected, half-block and braille drawn, no image protocol bytes");
}

async function systemMonitor(page, examples) {
    const session = await Session.start(page, examples, "system_monitor", 120, 44);
    for (const text of ["termite sysmon", "Per-core load", "Processes"]) await session.waitText(text);
    await session.resize(72, 32);
    await session.waitFor((screen) => !screen.includes("Per-core load") && screen.includes("Processes"),
        "the narrow layout");
    await session.press("q");
    await session.exit();
    console.log("xterm.js system monitor: wide layout, narrow relayout on resize, q exit");
}

const PAGE = `<!doctype html><meta charset="utf-8"><style>body{margin:0;background:#000}</style><div id="terminal"></div>`;

async function setup(page) {
    await page.setContent(PAGE);
    await page.addStyleTag({path: require.resolve("@xterm/xterm/css/xterm.css")});
    await page.addScriptTag({path: require.resolve("@xterm/xterm/lib/xterm.js")});
    await page.evaluate(() => {
        window.toHost = null;
        window.openTerminal = (columns, rows) => {
            if (window.term) window.term.dispose();
            const term = new window.Terminal({cols: columns, rows, fontSize: 14, fontFamily: "monospace",
                scrollback: 0, allowProposedApi: true});
            term.open(document.getElementById("terminal"));
            const send = (data) => window.hostInput(btoa(data));
            term.onData((data) => send(unescape(encodeURIComponent(data))));
            term.onBinary((data) => send(data));
            term.focus();
            window.term = term;
        };
        window.feed = (b64) => new Promise((resolve) => {
            const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
            window.term.write(bytes, resolve);
        });
        window.screenLines = () => {
            const buffer = window.term.buffer.active;
            const lines = [];
            for (let y = 0; y < window.term.rows; y++) {
                const line = buffer.getLine(buffer.viewportY + y);
                lines.push(line ? line.translateToString(true) : "");
            }
            return lines;
        };
        window.terminalModes = () => ({
            mouse: window.term.modes.mouseTrackingMode,
            bracketedPaste: window.term.modes.bracketedPasteMode,
            alternateScreen: window.term.buffer.active.type === "alternate",
        });
        window.cellBox = () => {
            const box = document.querySelector(".xterm-screen").getBoundingClientRect();
            return {x: box.x, y: box.y, width: box.width / window.term.cols, height: box.height / window.term.rows};
        };
    });
}

async function main() {
    const examples = process.argv[2];
    if (!examples) {
        console.error("usage: node tests/verify_xterm_js.cjs EXAMPLES_DIR [--chromium-single-process] [--screenshots DIR]");
        process.exit(2);
    }
    const shots = process.argv.indexOf("--screenshots");
    const screenshots = shots > 0 ? process.argv[shots + 1] : null;
    if (screenshots) fs.mkdirSync(screenshots, {recursive: true});
    const {chromium} = require("playwright");
    const args = process.argv.includes("--chromium-single-process") ? ["--single-process"] : [];
    const browser = await chromium.launch({args});
    try {
        const page = await browser.newPage({viewport: {width: 1400, height: 1000}});
        await page.exposeFunction("hostInput", (b64) => current && current.send({input: b64}));
        await setup(page);
        const run = async (check, ...rest) => {
            try {
                await check(page, examples, ...rest);
            } finally {
                if (current && current.child.exitCode === null) current.child.kill();
                current = null;
            }
        };
        const version = await page.evaluate(() => typeof window.Terminal);
        assert.equal(version, "function", "xterm.js loaded");
        await run(quickstart);
        await run(gallery, screenshots);
        await run(imageFallback, screenshots);
        await run(systemMonitor);
    } finally {
        await browser.close();
    }
}

main().catch((error) => {
    console.error(error);
    process.exit(1);
});
