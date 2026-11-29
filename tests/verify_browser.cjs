"use strict";

const assert = require("node:assert/strict");
const {spawn, spawnSync} = require("node:child_process");
const {once} = require("node:events");
const {createInterface} = require("node:readline");
const path = require("node:path");

function headlessFrame(replay) {
    const scene = {key: 1, kind: "column", children: [
        {key: 2, kind: "label", text: "Termite browser · A界"},
        {key: 3, kind: "editor", mode: "field"},
        {key: 4, kind: "button", text: "Action", action: 42},
    ]};
    const requests = [{op: "submit", root: scene}];
    for (const input of [
        {kind: "resize", columns: 80, rows: 16},
        {kind: "key", key: {character: "x"}, phase: "press"},
        {kind: "paste", text: "y"},
        {kind: "key", key: "tab", phase: "press"},
        {kind: "key", key: "enter", phase: "press"},
        {kind: "pointer", column: 0, row: 2, pointer: {down: "left"}},
        {kind: "resize", columns: 50, rows: 10},
    ]) {
        requests.push({op: "inject_interaction", input}, {op: "poll_interaction", timeout_ms: 0});
    }
    requests.push({op: "draw"});
    const result = spawnSync(replay, [], {
        input: requests.map((step) => JSON.stringify(step)).join("\n") + "\n",
        encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    const outputs = result.stdout.trim().split("\n").map(JSON.parse);
    assert.ok(outputs.some((reply) => reply && reply.outcome && reply.outcome.action === 42));
    const binary = Buffer.from(outputs.at(-1).snapshot, "hex");
    const cells = [];
    for (let offset = 4; offset < binary.length;) {
        const width = binary.readUInt16LE(offset);
        const foreground = css(binary.readUInt32LE(offset + 2), "#ffffff");
        const background = css(binary.readUInt32LE(offset + 6), "#000000");
        const bold = Boolean(binary[offset + 10]);
        const length = binary.readUInt32LE(offset + 11);
        offset += 15;
        const symbol = binary.subarray(offset, offset + length).toString();
        offset += length;
        cells.push({width, foreground, background, bold, symbol});
    }
    return {columns: binary.readUInt16LE(0), rows: binary.readUInt16LE(2), cells, cursor: null};
}

function css(code, fallback) {
    if (code === 0) return fallback;
    if (code === 1) return "#ffffff";
    if (code === 2) return "#00ffff";
    if (code === 260) return "#000080";
    if (code >> 24 === 1) return "#" + (code & 0xffffff).toString(16).padStart(6, "0");
    throw new Error("unexpected fixture color " + code);
}

async function boundedExit(exited) {
    let timer;
    try {
        return await Promise.race([
            exited,
            new Promise((_, reject) => {
                timer = setTimeout(() => reject(new Error("browser owner session did not close")), 5000);
            }),
        ]);
    } finally {
        clearTimeout(timer);
    }
}

async function verify() {
    const {chromium} = require("playwright");
    const host = spawn(path.resolve(process.argv[2]), [], {stdio: ["ignore", "pipe", "pipe"]});
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    let browser;
    try {
        const [url] = await once(output, "line");
        browser = await chromium.launch();
        const page = await browser.newPage({viewport: {width: 640, height: 256}});
        await page.addInitScript(() => {
            window.termiteFrames = [];
            document.addEventListener("termite:frame", (event) => {
                if (event.detail.frame) window.lastTermiteFrame = event.detail.frame;
                if (event.detail.routed) window.termiteFrames.push(event.detail.routed);
            }, true);
        });
        await page.goto(url);
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 80);
        assert.equal(await page.locator("#screen span").evaluateAll((cells) =>
            cells.find((cell) => cell.textContent === "界").style.width), "16px");
        const glyph = page.locator("#screen .cell-glyph").filter({hasText: "界"});
        const decoration = await glyph.evaluate((element) => {
            const style = getComputedStyle(element);
            return [style.fontStyle, style.textDecorationLine, style.borderBottomStyle, style.borderBottomColor];
        });
        assert.deepEqual(decoration, ["italic", "overline", "double", "rgb(0, 255, 255)"]);
        await page.mouse.move(4, 19);
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "text");
        await page.mouse.move(4, 35);
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "pointer");
        await page.mouse.move(4, 3);
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "");

        await page.keyboard.press("x");
        await page.waitForFunction(() => window.lastTermiteFrame.cells[80].symbol === "x");
        await page.locator("#screen").evaluate((screen) => {
            const data = new DataTransfer();
            data.setData("text/plain", "y");
            screen.dispatchEvent(new ClipboardEvent("paste", {clipboardData: data, bubbles: true}));
        });
        await page.waitForFunction(() => window.lastTermiteFrame.cells[81].symbol === "y");
        await page.mouse.move(0, 20);
        await page.mouse.down();
        await page.mouse.move(20, 45);
        await page.mouse.up();
        await page.waitForFunction(() => window.termiteFrames.some((frame) =>
            frame.input.kind === "pointer" && frame.input.pointer.drag === "left" && frame.target === 3));
        await page.keyboard.press("End");
        await page.keyboard.press("Tab");
        await page.keyboard.press("Enter");
        await page.waitForFunction(() => window.termiteFrames.some((frame) => frame.outcome.action === 42));
        await page.mouse.click(4, 35);
        await page.waitForFunction(() => window.termiteFrames.some((frame) =>
            frame.input.kind === "pointer" && frame.target === 4));
        await page.setViewportSize({width: 400, height: 160});
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 50 && window.lastTermiteFrame.rows === 10);
        const rendered = await page.evaluate(() => window.lastTermiteFrame);
        const projected = rendered.cells.map(({attributes, ...cell}) => cell);
        assert.deepEqual({...rendered, cells: projected}, headlessFrame(path.resolve(process.argv[3])));
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /ClientDisconnected/);
        console.log("Chromium input, wide-cell occupancy, resize, frame parity, and disconnect verified");
    } finally {
        if (browser) await browser.close();
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyProtocolClose() {
    const host = spawn(path.resolve(process.argv[2]), [], {stdio: ["ignore", "pipe", "pipe"]});
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [address] = await once(output, "line");
        const url = new URL(address);
        const token = url.hash.slice(1);
        const post = (version, message, origin = url.origin) => fetch(url.origin + "/session", {
            method: "POST",
            headers: {"Content-Type": "application/json", Origin: origin, "X-Termite-Token": token},
            body: JSON.stringify({version, message}),
        });
        const connect = {kind: "connect", input: {mouse: true}, columns: 7, rows: 4};
        assert.equal((await post(1, connect, "http://localhost")).status, 403);
        const connected = await post(1, connect);
        assert.equal(connected.status, 200);
        const connectedPayload = await connected.json();
        assert.equal(connectedPayload.pointer, null);
        assert.deepEqual(connectedPayload.frame.cells[0].attributes, {
            dim: false, italic: true, overline: true, reverse: false, hidden: false, strike: false,
            underline: "double", underline_color: "#00ffff", blink: "none",
        });
        for (const [row, expected] of [[1, "text"], [2, "pointer"], [0, null]]) {
            const response = await post(1, {
                kind: "input", input: {kind: "pointer", column: 0, row, pointer: "move"},
            });
            assert.equal(response.status, 200);
            const payload = await response.json();
            assert.equal(payload.pointer, expected);
            assert.equal(payload.frame, null);
        }
        assert.equal((await post(2, {kind: "refresh"})).status, 400);
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /ProtocolError/);
        console.log("Browser host origin checking, attributed frames, and protocol teardown verified");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

const checks = process.argv[3] === "--host-only"
    ? verifyProtocolClose()
    : verify().then(verifyProtocolClose);
checks.catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
