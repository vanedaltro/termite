"use strict";

// Drive the website's live WebAssembly demos in Chromium.
//
// Usage: node tests/verify_wasm.cjs SITE_WITH_WASM [SITE_WITHOUT_WASM] [--chromium-single-process]
//
// SITE_WITH_WASM is `python3 site/build.py --wasm termite_web.wasm --out DIR`
// output; SITE_WITHOUT_WASM, when given, is a build without --wasm. The check
// serves each directory over HTTP, opens the playground, clicks and types into
// the calculator, counter, to-do and system monitor demos, composes a to-do
// task through the input-method textarea, and reads the result back from the
// painted DOM cells. The counter is also driven through its accessibility
// mirror. Without the module it expects the fallback notes. Needs
// Playwright with Chromium on NODE_PATH.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const TYPES = {
    ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8", ".wasm": "application/wasm", ".png": "image/png",
    ".svg": "image/svg+xml", ".json": "application/json",
};

function serve(root) {
    const server = http.createServer((request, response) => {
        const url = new URL(request.url, "http://localhost");
        let file = path.join(root, decodeURIComponent(url.pathname));
        if (!file.startsWith(root)) file = root;
        if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, "index.html");
        fs.readFile(file, (error, data) => {
            if (error) {
                response.writeHead(404, {"Content-Type": "text/plain"});
                response.end("not found");
                return;
            }
            response.writeHead(200, {"Content-Type": TYPES[path.extname(file)] || "application/octet-stream"});
            response.end(data);
        });
    });
    return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

// The painted screen as text rows, rebuilt from each cell span's position.
async function screenText(frame) {
    return frame.evaluate(() => {
        const screen = document.querySelector("#screen");
        const columns = Number(screen.dataset.columns || 0);
        const rows = Array.from({length: Number(screen.dataset.rows || 0)}, () => Array(columns).fill(" "));
        for (const span of screen.querySelectorAll("span:not(.cursor)")) {
            const column = Math.round(parseFloat(span.style.left) / 8);
            const row = Math.round(parseFloat(span.style.top) / 16);
            if (rows[row]) rows[row][column] = span.textContent;
        }
        return rows.map((row) => row.join(""));
    });
}

async function waitForText(frame, pattern, label) {
    const deadline = Date.now() + 10_000;
    let rows = [];
    while (Date.now() < deadline) {
        rows = await screenText(frame);
        if (rows.some((row) => pattern.test(row))) return rows;
        await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw new Error(`${label}: ${pattern} never painted:\n${rows.join("\n")}`);
}

// Click the first painted occurrence of `text` (on `row` when given).
async function clickText(page, frame, text, row = null) {
    const rows = await screenText(frame);
    const found = rows.map((line, index) => [index, line.indexOf(text)])
        .find(([index, column]) => column >= 0 && (row === null || index === row));
    assert.ok(found, `"${text}" is not on screen:\n${rows.join("\n")}`);
    const box = await frame.locator("#screen").boundingBox();
    const [line, column] = found;
    await page.mouse.click(box.x + column * 8 + 4, box.y + line * 16 + 8);
}

async function demoFrame(page, name) {
    const element = page.locator(`iframe[src*="app=${name}"]`);
    await element.scrollIntoViewIfNeeded();
    const frame = await (await element.elementHandle()).contentFrame();
    await frame.waitForFunction(() => document.querySelector("#screen")?.dataset.columns, null, {timeout: 15_000});
    return frame;
}

async function verifyCalculator(page) {
    const frame = await demoFrame(page, "calculator");
    const screen = frame.locator("#screen");
    const expression = (rows) => rows.find((row) => /[=×÷+−]/.test(row) && !/[▔▁]/.test(row) && row.trim().length < 30) || "";
    // Click 7, the multiply key, then type the rest.
    await clickText(page, frame, " 7 ");
    await clickText(page, frame, "×");
    await waitForText(frame, /7 ×\s*$/, "calculator operator");
    assert.equal(await screen.evaluate((node) => document.activeElement === node), true);
    await page.keyboard.type("6");
    await page.keyboard.press("Enter");
    let rows = await waitForText(frame, /7 × 6 =/, "calculator result");
    assert.match(expression(rows), /7 × 6 =/);
    // A second calculation from the keyboard alone uses the stored result.
    await page.keyboard.type("/7=");
    rows = await waitForText(frame, /42 ÷ 7 =/, "calculator chained result");
    // `c` clears the expression line.
    await page.keyboard.type("c");
    const deadline = Date.now() + 5_000;
    while (Date.now() < deadline && (await screenText(frame)).some((row) => /÷ 7 =/.test(row))) {
        await new Promise((resolve) => setTimeout(resolve, 50));
    }
    assert.ok(!(await screenText(frame)).some((row) => /÷ 7 =/.test(row)), "clear resets the expression");
    console.log("WebAssembly calculator: clicks, typed keys, Enter, chaining and clear painted in the DOM");
}

async function verifyCounter(page) {
    const frame = await demoFrame(page, "counter");
    await waitForText(frame, /Count: 0/, "counter start");
    await clickText(page, frame, "[+]");
    await waitForText(frame, /Count: 1/, "counter increment");
    await clickText(page, frame, "[+]");
    await waitForText(frame, /Count: 2/, "counter second increment");
    await clickText(page, frame, "[-]");
    await waitForText(frame, /Count: 1/, "counter decrement");
    console.log("WebAssembly counter: button clicks update the painted count");
}

async function verifyCounterAccessibility(page) {
    // The painter mirrors the semantic tree for screen readers, as BrowserHost's page does.
    const frame = await demoFrame(page, "counter");
    const application = frame.getByRole("application");
    await application.waitFor({state: "attached"});
    assert.equal(await frame.locator("#screen > .cells").getAttribute("aria-hidden"), "true");
    const plus = frame.getByRole("button", {name: "[+]"});
    await plus.waitFor({state: "attached"});
    assert.equal(await frame.getByRole("button", {name: "[-]"}).count(), 1);
    const count = async () => Number((await screenText(frame)).join("\n").match(/Count: (-?\d+)/)[1]);
    const before = await count();
    // A screen reader's press on the mirrored button is an accessibility action.
    await plus.dispatchEvent("click");
    await waitForText(frame, new RegExp(`Count: ${before + 1}`), "counter accessibility action");
    await frame.waitForFunction((expected) => [...document.querySelectorAll("#screen .a11y div")]
        .some((element) => element.textContent === expected), `Count: ${before + 1}`);
    const snapshot = await frame.locator("#screen").ariaSnapshot();
    assert.ok(snapshot.includes('- button "[+]"') && snapshot.includes(`Count: ${before + 1}`), snapshot);
    console.log("WebAssembly counter: the accessibility mirror exposes the buttons by role and name, and a press on one counts");
}

async function verifyTodo(page) {
    const frame = await demoFrame(page, "todo");
    await waitForText(frame, /0 of 3 done/, "to-do start");
    await clickText(page, frame, "What needs doing?");
    await page.keyboard.type("Ship the wasm demo");
    await page.keyboard.press("Enter");
    await waitForText(frame, /\[ \] Ship the wasm demo/, "to-do added task");
    await waitForText(frame, /0 of 4 done/, "to-do count after adding");
    await clickText(page, frame, "Buy milk");
    await waitForText(frame, /\[x\] Buy milk/, "to-do ticked task");
    await waitForText(frame, /1 of 4 done/, "to-do count after ticking");
    console.log("WebAssembly to-do list: typing, Enter and clicks add and tick tasks");
}

// The demos load the same painter, so its input-method textarea follows the
// to-do field's caret and composition events become `compose` inputs.
async function verifyTodoComposition(page) {
    const frame = await demoFrame(page, "todo");
    await clickText(page, frame, "What needs doing?");
    await frame.waitForFunction(() => document.activeElement?.matches("#screen textarea.composer"),
        null, {timeout: 10_000});
    const caret = await frame.evaluate(() => {
        const composer = document.activeElement;
        return [composer.style.left, composer.style.top, composer.getAttribute("aria-hidden")];
    });
    const fire = (type, data) => frame.evaluate(([type, data]) => {
        document.activeElement.dispatchEvent(new CompositionEvent(type, {data, bubbles: true}));
    }, [type, data]);
    await fire("compositionstart", "");
    await fire("compositionupdate", "ぎゅうにゅう");
    // screenText leaves a blank in the second column of each wide cluster.
    await waitForText(frame, /ぎ ゅ う に ゅ う/, "to-do preedit");
    await fire("compositionupdate", "牛乳");
    await fire("compositionend", "牛乳");
    await page.keyboard.press("Enter");
    await waitForText(frame, /\[ \] 牛 乳/, "to-do task typed with an input method");
    assert.equal(caret[2], "true");
    console.log(`WebAssembly to-do list: the input-method textarea sat on the caret (${caret[0]}, ${caret[1]}) and a composed task was added`);
}

async function verifyMonitor(page) {
    const frame = await demoFrame(page, "monitor");
    let rows = await waitForText(frame, /termite sysmon/, "monitor start");
    const uptime = () => (rows.join("\n").match(/up 3d (\d\d:\d\d:\d\d)/) || [])[1];
    const first = uptime();
    assert.ok(first, `no uptime:\n${rows.join("\n")}`);
    assert.ok(rows.some((row) => /CPU · last 3 min/.test(row)), rows.join("\n"));
    // The heartbeat alone advances the clock, and the monitor samples each new second.
    const deadline = Date.now() + 10_000;
    while (Date.now() < deadline && uptime() === first) {
        await new Promise((resolve) => setTimeout(resolve, 100));
        rows = await screenText(frame);
    }
    assert.notEqual(uptime(), first, "the monitor did not update while idle");
    // Give it the keyboard, then open the key help.
    await clickText(page, frame, "termite sysmon");
    await page.keyboard.type("?");
    await waitForText(frame, /close this help/, "monitor help");
    await page.keyboard.type("?");
    await waitForText(frame, /Processes · by CPU/, "monitor help closed");
    console.log(`WebAssembly system monitor: sampled ${first} then ${uptime()} while idle, and ? toggled the help`);
}

async function verifyHeartbeat(page, origin) {
    // The painter's heartbeat keeps sending refresh packets while idle; each one
    // advances the session clock (crates/termite-web/tests/demos.rs checks the clock).
    await page.goto(`${origin}/demo/index.html?app=todo`);
    const frame = page.mainFrame();
    await frame.waitForFunction(() => document.querySelector("#screen")?.dataset.columns);
    // Wait for eight refreshes with a generous deadline instead of counting
    // them in a fixed window: a loaded runner can slow the heartbeat down.
    const started = Date.now();
    const sequences = await page.evaluate(() => new Promise((resolve) => {
        const seen = [];
        const timeout = setTimeout(() => resolve(seen), 30000);
        document.querySelector("#screen").addEventListener("termite:frame", (event) => {
            seen.push(event.detail.sequence);
            if (seen.length >= 8) {
                clearTimeout(timeout);
                resolve(seen);
            }
        });
    }));
    const seconds = ((Date.now() - started) / 1000).toFixed(1);
    assert.ok(sequences.length >= 8, `the heartbeat refreshed only ${sequences.length} times in 30 s`);
    assert.ok(sequences.every((sequence, index) => index === 0 || sequence === sequences[index - 1] + 1));
    console.log(`WebAssembly heartbeat: ${sequences.length} ordered refreshes in ${seconds} s idle`);
}

async function verifyErrors(page, origin) {
    await page.goto(`${origin}/demo/index.html?app=missing`);
    await page.waitForSelector("#status:not([hidden])");
    assert.match(await page.textContent("#status"), /no demo called "missing"/);
}

async function verifyMissing(page, origin) {
    await page.goto(`${origin}/playground.html`);
    assert.equal(await page.locator(".demo-missing").count(), 4);
    assert.equal(await page.locator(".demo iframe").count(), 0);
    assert.match(await page.textContent(".demo-missing .note"), /just wasm/);
    await page.goto(`${origin}/demo/index.html?app=calculator`);
    await page.waitForSelector("#status:not([hidden])");
    assert.match(await page.textContent("#status"), /no WebAssembly demos/);
    assert.equal(await page.getAttribute("html", "data-termite"), "unavailable");
    console.log("Site without the module: playground notes and the demo page message shown");
}

async function main() {
    const [built, missing] = process.argv.slice(2).filter((argument) => !argument.startsWith("--"));
    if (!built) {
        console.error("usage: node tests/verify_wasm.cjs SITE_WITH_WASM [SITE_WITHOUT_WASM] [--chromium-single-process]");
        process.exit(2);
    }
    const root = path.resolve(built);
    assert.ok(fs.existsSync(path.join(root, "demo/termite_web.wasm")), `${root} was built without --wasm`);
    const {chromium} = require("playwright");
    const args = process.argv.includes("--chromium-single-process") ? ["--single-process"] : [];
    const browser = await chromium.launch({args});
    const servers = [];
    try {
        const server = await serve(root);
        servers.push(server);
        const origin = `http://127.0.0.1:${server.address().port}`;
        const page = await browser.newPage({viewport: {width: 1100, height: 900}});
        const errors = [];
        page.on("pageerror", (error) => errors.push(error.message));
        await page.goto(`${origin}/index.html`);
        const landing = await demoFrame(page, "calculator");
        await waitForText(landing, /[C÷]/, "landing calculator");
        assert.equal(await page.locator('.hero img[src$="app-system-monitor.png"]').count(), 1);
        console.log("Landing page: the system monitor screenshot shows and the live calculator paints");
        await page.goto(`${origin}/playground.html`);
        await verifyCalculator(page);
        await verifyCounter(page);
        await verifyCounterAccessibility(page);
        await verifyTodo(page);
        await verifyTodoComposition(page);
        await verifyMonitor(page);
        await verifyHeartbeat(page, origin);
        await verifyErrors(page, origin);
        assert.deepEqual(errors, []);
        if (missing) {
            const fallback = await serve(path.resolve(missing));
            servers.push(fallback);
            await verifyMissing(page, `http://127.0.0.1:${fallback.address().port}`);
        }
        console.log("Chromium verified the WebAssembly demos");
    } finally {
        await browser.close();
        for (const server of servers) server.close();
    }
}

main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
