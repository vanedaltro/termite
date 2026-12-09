"use strict";

const assert = require("node:assert/strict");
const {spawn, spawnSync} = require("node:child_process");
const {once} = require("node:events");
const {createInterface} = require("node:readline");
const path = require("node:path");

function replayReplies(replay, requests) {
    const result = spawnSync(replay, [], {
        input: requests.map((step) => JSON.stringify(step)).join("\n") + "\n",
        encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim().split("\n").map(JSON.parse);
}

async function verifySvgClipping(page, replay) {
    const style = {bold: true};
    const attributes = {italic: true};
    const replies = replayReplies(replay, [
        {op: "submit", root: {kind: "rich_text", key: 1, spans: [
            {text: " "}, {text: "f", style, attributes},
            {text: " "}, {text: "界", style, attributes},
        ]}},
        {op: "snapshot_svg"},
    ]);
    const ink = await page.evaluate(async (svg) => {
        const image = new Image();
        image.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = 48;
        canvas.height = 16;
        const context = canvas.getContext("2d");
        context.drawImage(image, 0, 0);
        const {data} = context.getImageData(0, 0, canvas.width, canvas.height);
        const cells = Array(6).fill(false);
        for (let offset = 0; offset < data.length; offset += 4) {
            if (data[offset] || data[offset + 1] || data[offset + 2]) {
                const column = (offset / 4) % canvas.width;
                cells[Math.floor(column / 8)] = true;
            }
        }
        return cells;
    }, replies.at(-1).svg);
    const [before, narrow, between, wideLeft, wideRight, after] = ink;
    assert.deepEqual([before, narrow, between, after], [false, true, false, false]);
    assert.ok(wideLeft || wideRight, "the exported wide glyph has visible ink");
}

async function verifySvgDecorations(page, replay) {
    const {svg} = replayReplies(replay, [
        {op: "submit", root: {kind: "rich_text", key: 1, spans: [
            {text: " ", attributes: {underline: "single", underline_color: 0x0100ff00}},
            {text: "界", attributes: {underline: "double", underline_color: 2}},
            {text: "H", style: {background: 0x01123456}, attributes: {
                hidden: true, underline: "double", underline_color: 2, overline: true,
            }},
            {text: " "},
        ]}},
        {op: "snapshot_svg"},
    ]).at(-1);
    const pixels = await page.evaluate(async (svg) => {
        const image = new Image();
        image.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = 40;
        canvas.height = 16;
        const context = canvas.getContext("2d");
        context.drawImage(image, 0, 0);
        const colors = (column, row, width, height) => {
            const {data} = context.getImageData(column, row, width, height);
            const rgb = new Set();
            for (let offset = 0; offset < data.length; offset += 4) {
                rgb.add(data.slice(offset, offset + 3).join(","));
            }
            return [...rgb];
        };
        return {
            spaceUnderline: colors(0, 15, 8, 1),
            upperWideUnderline: colors(8, 13, 16, 1),
            lowerWideUnderline: colors(8, 15, 16, 1),
            hidden: colors(24, 0, 8, 16),
            after: colors(32, 0, 8, 16),
        };
    }, svg);
    assert.deepEqual(pixels, {
        spaceUnderline: ["0,255,0"],
        upperWideUnderline: ["0,255,255"],
        lowerWideUnderline: ["0,255,255"],
        hidden: ["18,52,86"],
        after: ["0,0,0"],
    });
}

function headlessFrame(replay) {
    const scene = {key: 1, kind: "column", children: [
        {key: 2, kind: "header", id: "heading", options: {expand_on_click: true}},
        {key: 3, kind: "editor", mode: "field"},
        {key: 4, kind: "button", text: "Action", action: 42},
        {key: 5, kind: "footer", options: {
            animated_scroll: true, compact: true, deduplicate_actions: true,
            groups: [{label: "Commands", actions: [43, 44], compact: true}],
        }},
        {key: 6, kind: "markup", source: "[blink]Slow[/] [rapid-blink]Fast[/] [hidden blink]H[/]"},
    ]};
    const requests = [
        {op: "submit", root: scene},
        {op: "set_title", title: "Termite browser · A界"},
        {op: "bind_key", scope: "screen", binding: {
            shortcut: {key: {character: "k"}}, action: 43, label: "Open",
        }},
        {op: "bind_key", scope: "screen", binding: {
            shortcut: {key: {character: "j"}}, action: 43, label: "Alias",
        }},
        {op: "bind_key", scope: "screen", binding: {
            shortcut: {key: {character: "v"}}, action: 44, label: "View",
        }},
        {op: "stylesheet", css: "#heading { text-style: italic uu overline; underline-color: cyan; }"},
    ];
    for (const input of [
        {kind: "resize", columns: 80, rows: 16},
        {kind: "key", key: {character: "x"}, phase: "press"},
        {kind: "paste", text: "y"},
        {kind: "key", key: "tab", phase: "press"},
        {kind: "key", key: "enter", phase: "press"},
        {kind: "pointer", column: 0, row: 2, pointer: {down: "left"}},
        {kind: "pointer", column: 0, row: 3, pointer: {down: "left"}},
        {kind: "resize", columns: 50, rows: 10},
    ]) {
        requests.push({op: "inject_interaction", input}, {op: "poll_interaction", timeout_ms: 0});
    }
    requests.push({op: "snapshot_attributed"});
    const outputs = replayReplies(replay, requests);
    assert.ok(outputs.some((reply) => reply && reply.outcome && reply.outcome.action === 42));
    assert.ok(outputs.some((reply) => reply?.target === 5 && reply.outcome?.action === 43));
    const snapshot = outputs.at(-1);
    assert.equal(snapshot.version, 1);
    const binary = Buffer.from(snapshot.snapshot, "hex");
    assert.equal(binary.subarray(0, 4).toString(), "TMAS");
    assert.equal(binary.readUInt16LE(4), 1);
    const columns = binary.readUInt16LE(6);
    const rows = binary.readUInt16LE(8);
    const cells = [];
    let offset = 10;
    for (let index = 0; index < columns * rows; index++) {
        const width = binary.readUInt16LE(offset);
        const foreground = css(binary.readUInt32LE(offset + 2), "#ffffff");
        const background = css(binary.readUInt32LE(offset + 6), "#000000");
        const bold = Boolean(binary[offset + 10]);
        const flags = binary.readUInt16LE(offset + 11);
        const underlineColor = binary.readUInt32LE(offset + 13);
        const length = binary.readUInt32LE(offset + 17);
        offset += 21;
        const symbol = binary.subarray(offset, offset + length).toString();
        offset += length;
        const cell = {width, foreground, background, bold, symbol};
        if (flags || underlineColor) {
            const has = (bit) => Boolean(flags & (1 << bit));
            cell.attributes = {
                dim: has(0), italic: has(1), overline: has(2), reverse: has(3),
                hidden: has(4), strike: has(5),
                underline: has(7) ? "double" : has(6) ? "single" : "none",
                underline_color: css(underlineColor, null),
                blink: has(9) ? "rapid" : has(8) ? "slow" : "none",
            };
        }
        cells.push(cell);
    }
    assert.equal(offset, binary.length);
    return {columns, rows, cells, cursor: null};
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
        const args = process.argv[4] === "--chromium-single-process" ? ["--single-process"] : [];
        browser = await chromium.launch({args});
        const page = await browser.newPage({viewport: {width: 640, height: 256}, reducedMotion: "no-preference"});
        await verifySvgClipping(page, path.resolve(process.argv[3]));
        await verifySvgDecorations(page, path.resolve(process.argv[3]));
        await page.addInitScript(() => {
            window.termiteFrames = [];
            document.addEventListener("termite:frame", (event) => {
                if (event.detail.frame) {
                    window.lastTermiteFrame = event.detail.frame;
                    (window.termiteViews ||= []).push(
                        event.detail.frame.cells.map((cell) => cell.symbol).join(""));
                }
                if (event.detail.routed) window.termiteFrames.push(event.detail.routed);
            }, true);
        });
        await page.goto(url);
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 80);
        assert.deepEqual(await page.evaluate(() => {
            const footer = window.lastTermiteFrame.cells.slice(240, 320);
            return [footer.map((cell) => cell.symbol).join("").trimEnd(), footer[0].bold];
        }), ["k v Commands", true]);
        assert.equal(await page.locator("#screen span").evaluateAll((cells) =>
            cells.find((cell) => cell.textContent === "界").style.width), "16px");
        const glyph = page.locator("#screen .cell-glyph").filter({hasText: "界"});
        const decoration = await glyph.evaluate((element) => {
            const style = getComputedStyle(element);
            return [style.fontStyle, style.textDecorationLine, style.borderBottomStyle, style.borderBottomColor];
        });
        assert.deepEqual(decoration, ["italic", "overline", "double", "rgb(0, 255, 255)"]);
        const slow = page.locator("#screen .blink-slow").first();
        const rapid = page.locator("#screen .blink-rapid").first();
        const hidden = page.locator("#screen .cell-glyph").filter({hasText: /^H$/});
        assert.equal(await slow.evaluate((element) => getComputedStyle(element).animationDuration), "1s");
        assert.equal(await rapid.evaluate((element) => getComputedStyle(element).animationDuration), "0.4s");
        assert.deepEqual(await hidden.evaluate((element) => {
            const style = getComputedStyle(element);
            return [style.visibility, style.animationName, element.parentElement.style.width];
        }), ["hidden", "none", "8px"]);
        await page.emulateMedia({reducedMotion: "reduce"});
        assert.equal(await slow.evaluate((element) => getComputedStyle(element).animationName), "none");
        assert.equal(await rapid.evaluate((element) => getComputedStyle(element).animationName), "none");
        await page.emulateMedia({reducedMotion: "no-preference"});
        await page.mouse.move(4, 19);
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "text");
        await page.mouse.move(4, 35);
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "pointer");
        await page.locator("#screen").dispatchEvent("pointerleave", {
            pointerId: 1, clientX: 4, clientY: 35,
        });
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "", null, {timeout: 2000});
        for (const [type, x] of [["pointercancel", 4], ["lostpointercapture", 4], ["pointerup", -4]]) {
            const screen = page.locator("#screen");
            await screen.evaluate((element) => {
                element.addEventListener("pointerdown", (event) => {
                    element.dataset.testPointerId = event.pointerId;
                }, {once: true});
            });
            const start = await page.evaluate(() => window.termiteFrames.length);
            await page.mouse.down();
            await page.waitForFunction((start) => window.termiteFrames.slice(start).some((frame) =>
                frame.input.pointer?.down === "left" && frame.target === 4), start);
            await screen.evaluate((element, [type, x]) => {
                element.dispatchEvent(new PointerEvent(type, {
                    pointerId: Number(element.dataset.testPointerId),
                    clientX: x, clientY: 35, button: 0, bubbles: true,
                }));
            }, [type, x]);
            await page.waitForFunction((start) => window.termiteFrames.slice(start).some((frame) =>
                frame.input.pointer?.up === "left" && frame.target === null), start, {timeout: 2000});
            await page.mouse.up();
        }
        await page.mouse.move(4, 3);
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "pointer");
        await page.mouse.move(4, 67);
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "");

        await page.mouse.click(4, 19);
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
            frame.input.kind === "pointer" && frame.input.pointer.up === "left" &&
            frame.target === 4 && frame.outcome.action === 42));
        await page.mouse.move(4, 51);
        await page.waitForFunction(() => document.querySelector("#screen").style.cursor === "pointer");
        await page.mouse.click(4, 51);
        await page.waitForFunction(() => window.termiteFrames.some((frame) =>
            frame.input.kind === "pointer" && frame.target === 5 && frame.outcome.action === 43));
        assert.equal(await page.evaluate(() => window.termiteFrames.filter((frame) =>
            frame.input.kind === "pointer" && frame.outcome.action === 42).length), 1);
        await page.setViewportSize({width: 400, height: 160});
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 50 && window.lastTermiteFrame.rows === 10);
        const rendered = await page.evaluate(() => window.lastTermiteFrame);
        assert.deepEqual(rendered, headlessFrame(path.resolve(process.argv[3])));

        await page.mouse.click(4, 19);
        const blinkSamples = await page.locator("#screen").evaluate(async (screen) => {
            const samples = {slow: [], rapid: []};
            for (let index = 0; index < 18; index++) {
                const repaint = new Promise((resolve, reject) => {
                    const timeout = setTimeout(() => {
                        screen.removeEventListener("termite:frame", onFrame);
                        reject(new Error("Timed out waiting for a browser repaint"));
                    }, 2000);
                    function onFrame(event) {
                        if (!event.detail.frame) return;
                        clearTimeout(timeout);
                        screen.removeEventListener("termite:frame", onFrame);
                        requestAnimationFrame(resolve);
                    }
                    screen.addEventListener("termite:frame", onFrame);
                });
                screen.dispatchEvent(new KeyboardEvent("keydown", {
                    key: index % 2 ? "Backspace" : "z",
                    bubbles: true,
                }));
                await repaint;
                for (const mode of ["slow", "rapid"]) {
                    const glyph = screen.querySelector(`.blink-${mode}`);
                    samples[mode].push(getComputedStyle(glyph).opacity);
                }
                await new Promise((resolve) => setTimeout(resolve, 70));
            }
            return samples;
        });
        for (const mode of ["slow", "rapid"]) {
            assert.deepEqual(new Set(blinkSamples[mode]), new Set(["0", "1"]), mode);
        }

        await page.setViewportSize({width: 32, height: 80});
        await page.waitForFunction(() =>
            window.lastTermiteFrame?.columns === 4 && window.lastTermiteFrame.cells[12].symbol === "k");
        await page.mouse.move(12, 51);
        await page.mouse.wheel(0, 80);
        await page.waitForFunction(() =>
            window.lastTermiteFrame.cells[12].symbol === " " && window.lastTermiteFrame.cells[13].symbol === "v");
        const previousFrames = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(12, 51);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((frame) =>
            frame.input.kind === "pointer" && frame.target === 5 && frame.outcome.action === 44),
        previousFrames);

        await page.setViewportSize({width: 160, height: 128});
        await page.waitForFunction(() =>
            window.lastTermiteFrame?.columns === 20 && window.lastTermiteFrame.cells[0].symbol === "T");
        await page.mouse.click(4, 3);
        await page.waitForFunction(() =>
            window.lastTermiteFrame.cells[0].symbol === " " && window.lastTermiteFrame.cells[20].symbol === "T");
        await page.mouse.click(4, 19);
        await page.waitForFunction(() => window.lastTermiteFrame.cells[0].symbol === "T");

        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /ClientDisconnected/);
        console.log("Chromium SVG glyph clipping and decoration colors, input, pointer exit and cancellation, button activation, header expansion, footer scrolling, attributed frames, conceal, blink across repaints, reduced motion, and disconnect verified");
        await verifyScreenOverlay(page);
        await verifySyntax(page);
        await verifyChartPresentation(page);
        await verifyPlots(page);
        await verifyLiveSeries(page);
        await verifyChartAxes(page);
        await verifySummaryCharts(page);
        await verifyScrollMotion(page);
        await verifyScrollAnchor(page);
        await verifyTabTrack(page);
        await verifyLoadingCover(page);
        await verifyStructuredList(page);
        await verifyMaximize(page);
        await verifyKeymaps(page);
        await verifyComposition(page);
        await verifySplitPanes(page);
        await verifyChartInteraction(page);
        await verifyBreakpoints(page);
        await verifyImages(page);
        await verifyWidgetParts(page);
        await verifyDeferredMount(page);
        await verifyItemGrid(page);
        await verifyEditorDecorations(page);
        await verifyNotifications(page);
        await verifySystemCommands(page);
        await verifyClipboard(page);
        await verifyScreenSelection(page);
        await verifyHeaderClock(page);
        await verifyComponentNotifications(page);
        await verifyCommandFuzzy(page);
        await verifyAccessibilityMirror(page);
        await verifyDevtools(page);
    } finally {
        if (browser) await browser.close();
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyDevtools(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--devtools"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    const lines = output[Symbol.asyncIterator]();
    let inspector;
    try {
        const url = (await lines.next()).value;
        const devtoolsUrl = (await lines.next()).value;
        // The inspector listens on loopback behind its own random token.
        assert.match(devtoolsUrl, /^http:\/\/127\.0\.0\.1:\d+\/#[0-9a-f]{48}$/);
        assert.notEqual(new URL(devtoolsUrl).port, new URL(url).port);
        await page.setViewportSize({width: 240, height: 96});
        await page.goto(url);
        const cell = (column, row) => page.evaluate(([column, row]) => {
            const frame = window.lastTermiteFrame;
            return frame.cells[row * frame.columns + column];
        }, [column, row]);
        const waitCell = (column, row, field, value) => page.waitForFunction(([column, row, field, value]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === 30 && frame.cells[row * frame.columns + column][field] === value;
        }, [column, row, field, value]);
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 30
            && window.lastTermiteFrame.cells.slice(30, 34).map((cell) => cell.symbol).join("") === "Save");
        await waitCell(0, 1, "foreground", "#00ff00");
        const background = (await cell(0, 1)).background;
        const quitBackground = (await cell(0, 2)).background;

        // Open the inspector as a popup: single-process Chromium keeps one context.
        [inspector] = await Promise.all([
            page.waitForEvent("popup"),
            page.evaluate((address) => void window.open(address, "_blank", "popup"), devtoolsUrl),
        ]);
        await inspector.waitForLoadState();
        assert.equal(new URL(inspector.url()).hash, "", "the token leaves the address bar");
        const save = inspector.locator('#tree button[data-key="3"]');
        await save.waitFor();
        assert.match(await save.textContent(), /^button#save\.primary 3 \[0, 1, 30, 1\]$/);
        assert.match(await inspector.locator('#tree button[data-key="2"]').textContent(), /^label#title\.hero 2/);

        // The Accessibility tab lists the semantic tree and the screen-reader text.
        await inspector.locator("#accessibility-tab").click();
        const semanticSave = inspector.locator('#a11y-tree li[data-key="3"]');
        await semanticSave.waitFor();
        assert.match(await semanticSave.textContent(), /^button Save/);
        await inspector.waitForFunction(() => document.querySelector("#a11y-text").textContent.includes("button Save"));
        await inspector.locator("#components-tab").click();
        await save.waitFor({state: "visible"});

        // Selecting a node shows its cascade and outlines it in the terminal.
        await save.click();
        await inspector.locator('#style .rule[data-selector="#save"]').waitFor();
        assert.deepEqual(await inspector.locator("#style .rule .selector").allTextContents(),
            ["#save", ".primary", "button"]);
        assert.match(await inspector.locator('#style .rule[data-selector="#save"]').textContent(),
            /specificity \(1, 0, 0\)/);
        assert.equal(await inspector.locator("#style .declaration.overridden").count(), 2);
        assert.equal(await inspector.locator('#final-values tr[data-property="color"] .value').textContent(), "#00ff00");
        assert.match(await inspector.locator("#painted-cell").textContent(), /#00ff00 on/);
        await page.waitForFunction(([before]) => {
            const cells = window.lastTermiteFrame.cells;
            return cells[30].background !== before && cells[59].background === cells[30].background;
        }, [background]);
        assert.equal((await cell(0, 2)).background, quitBackground, "the outline covers only the selection");

        // A stylesheet edit applies through the reload path and repaints the terminal.
        const source = await inspector.locator("#css").inputValue();
        assert.match(source, /#save \{ color: #00ff00; \}/);
        await inspector.locator("#css").fill(source.replace("#00ff00", "#0000ff"));
        await inspector.locator("#apply").click();
        await inspector.waitForFunction(() => document.querySelector("#diagnostic").textContent === "Applied");
        await waitCell(0, 1, "foreground", "#0000ff");
        await inspector.waitForFunction(() =>
            document.querySelector('#final-values tr[data-property="color"] .value')?.textContent === "#0000ff");
        // An invalid edit keeps the last valid stylesheet and reports where it failed.
        await inspector.locator("#css").fill("#save { color: #00ff00; }\n#save { color: nope; }");
        await inspector.locator("#apply").click();
        await inspector.waitForFunction(() => document.querySelector("#diagnostic.error")?.textContent.includes("line 2"));
        await new Promise((resolve) => setTimeout(resolve, 300));
        assert.equal((await cell(0, 1)).foreground, "#0000ff");

        // Input in the terminal reaches the event log, which filters by kind and text.
        await page.mouse.click(4, 24);
        await inspector.waitForFunction(() => [...document.querySelectorAll('#events li[data-kind="action"]')]
            .some((item) => item.textContent.includes('{"action":7}')));
        await inspector.locator("#event-filter").fill("action");
        await inspector.waitForFunction(() => [...document.querySelectorAll("#events li")]
            .every((item) => item.textContent.includes("action")));
        await inspector.locator('#event-kinds input[value="action"]').uncheck();
        await inspector.waitForFunction(() => !document.querySelector('#events li[data-kind="action"]'));
        await inspector.locator('#event-kinds input[value="stylesheet"]').waitFor();
        await inspector.locator("#event-filter").fill("");
        assert.ok(await inspector.locator('#events li[data-kind="stylesheet"]').count() >= 2);

        // Frame timings arrive as the terminal draws.
        await inspector.waitForFunction(() => document.querySelectorAll("#timings tbody tr").length > 0);
        assert.match(await inspector.locator("#timing-summary").textContent(), /frames/);

        // Terminal inspect mode can be toggled from the inspector, and the outline cleared.
        await inspector.locator("#inspect-mode").check();
        await page.waitForFunction(() => window.lastTermiteFrame.cells.slice(0, 30)
            .map((cell) => cell.symbol).join("").includes("Inspect"));
        await inspector.locator("#inspect-mode").uncheck();
        await page.waitForFunction(() => window.lastTermiteFrame.cells.slice(0, 14)
            .map((cell) => cell.symbol).join("") === "Inspector demo");
        await inspector.locator("#clear-selection").click();
        await waitCell(0, 1, "background", background);

        // The contrast overlay lists low-contrast text and marks it in the terminal.
        await inspector.locator("#css").fill("#save { color: #666666; background: #333333; }");
        await inspector.locator("#apply").click();
        await inspector.waitForFunction(() => document.querySelector("#diagnostic").textContent === "Applied");
        await waitCell(0, 1, "background", "#333333");
        await inspector.locator("#contrast-overlay").check();
        const finding = inspector.locator('#contrast-findings tr[data-key="3"]');
        await finding.waitFor();
        assert.match(await finding.textContent(), /^3Save#666666 on #3333332\.20:1$/);
        assert.match(await inspector.locator("#contrast-summary").textContent(), /1 text runs below AA/);
        await page.waitForFunction(() => {
            const cells = window.lastTermiteFrame.cells;
            return cells.slice(30, 34).every((cell) => cell.background !== "#333333")
                && cells[40].background === "#333333";
        });
        assert.equal(await page.evaluate(() => window.lastTermiteFrame.cells.slice(30, 34)
            .map((cell) => cell.symbol).join("")), "Save", "the overlay keeps the glyphs");
        await inspector.locator("#contrast-overlay").uncheck();
        await waitCell(0, 1, "background", "#333333");
        assert.equal(await inspector.locator("#contrast-findings tbody tr").count(), 0);

        // The API refuses requests without the token.
        assert.equal(await inspector.evaluate(async () =>
            (await fetch("/api", {method: "POST", body: '{"op":"devtools_tree"}'})).status), 403);
        await inspector.close();
        inspector = undefined;
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /Action\(7\)/);
        console.log("Chromium verified the live inspector tree, computed style, terminal outline, stylesheet edits, contrast overlay, event log and timings");
    } finally {
        if (inspector) await inspector.close();
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifySyntax(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--syntax"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 64});
        await page.goto(url);
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 24);
        if (trace.includes("SyntaxUnavailable")) {
            console.log("Chromium syntax profiles skipped: the library lacks the syntax feature");
            return;
        }
        const cell = (column, row = 0) => page.evaluate(([column, row]) => {
            const {cells, columns} = window.lastTermiteFrame;
            const {symbol, width, foreground, attributes} = cells[row * columns + column];
            return [symbol, width, foreground, Boolean(attributes?.italic)];
        }, [column, row]);
        const styled = (column, symbol) => page.waitForFunction(([column, symbol]) => {
            const found = window.lastTermiteFrame.cells[column];
            return found.symbol === symbol && found.attributes?.italic;
        }, [column, symbol]);
        await styled(2, "a");
        assert.deepEqual(await cell(0), ["[", 1, "#ffffff", false]);
        assert.deepEqual(await cell(2), ["a", 1, "#008000", true]);
        const italicGlyph = page.locator("#screen > .cells > span > i.cell-glyph").filter({hasText: /^a$/}).first();
        assert.equal(await italicGlyph.evaluate((glyph) => glyph.style.fontStyle), "italic");
        // A click places the caret before "a"; a typed wide glyph joins the string.
        await page.mouse.click(2 * 8 + 4, 8);
        await page.locator("#screen").evaluate((screen) => screen.dispatchEvent(
            new KeyboardEvent("keydown", {key: "界", bubbles: true, cancelable: true})));
        await styled(2, "界");
        assert.deepEqual(await cell(2), ["界", 2, "#008000", true]);
        assert.deepEqual(await cell(4), ["a", 1, "#008000", true]);
        await page.keyboard.press("Control+z");
        await styled(2, "a");
        // A wider viewport repaints the same syntax over more columns.
        await page.setViewportSize({width: 256, height: 64});
        await page.waitForFunction(() => window.lastTermiteFrame.columns === 32);
        await styled(2, "a");
        assert.deepEqual(await cell(5), ["]", 1, "#ffffff", false]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium syntax profile paint, wide input, undo and resize verified");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyScreenOverlay(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--screen-overlays"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 128});
        await page.goto(url);
        const raisedAt = (columns, column, row) => page.waitForFunction(([columns, column, row]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns &&
                frame.cells.slice(row * columns + column, row * columns + column + 6)
                    .map((cell) => cell.symbol).join("") === "Raised";
        }, [columns, column, row]);
        await raisedAt(24, 12, 2);
        assert.equal(await page.evaluate(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[2 * columns + 12].foreground;
        }), "#808080");
        assert.equal(await page.evaluate(() =>
            window.lastTermiteFrame.cells.slice(72, 87).map((cell) => cell.symbol).join("")),
            "Mode    Overlay");
        const stop = page.locator("#screen > .cells > span").filter({hasText: /^O$/}).first();
        assert.deepEqual(await stop.evaluate((cell) => [cell.style.left, cell.style.top]),
            ["64px", "48px"]);
        const halfBlocks = () => page.evaluate(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return [cells[4 * columns], cells[5 * columns + 1]]
                .map(({symbol, foreground, background}) => [symbol, foreground, background]);
        });
        const expected = [["▀", "#800000", "#000080"], ["▀", "#008080", "#800080"]];
        assert.deepEqual(await halfBlocks(), expected);
        const groupedBars = (column) => page.evaluate((column) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells.slice(5 * columns + column, 5 * columns + column + 2)
                .map(({symbol}) => symbol).join("");
        }, column);
        assert.equal(await groupedBars(7), "⢸•");
        await page.mouse.move(4, 19);
        await page.mouse.wheel(0, 80);
        await raisedAt(24, 12, 1);
        await page.setViewportSize({width: 128, height: 128});
        await raisedAt(16, 8, 1);
        assert.deepEqual(await halfBlocks(), expected);
        assert.equal(await groupedBars(4), "⡇•");
        await page.mouse.click(9 * 8 + 4, 19);
        await page.waitForFunction(() => window.termiteFrames.some((event) =>
            event.target === 4 && event.outcome.action === 52));
        await page.setViewportSize({width: 128, height: 176});
        const highlightedChoice = (symbol) => page.waitForFunction((symbol) => {
            const {cells, columns, rows} = window.lastTermiteFrame;
            return rows === 11 && [8, 9, 10].some((row) => {
                const cell = cells[row * columns + 4];
                return cell.symbol === symbol && cell.bold;
            });
        }, symbol);
        await page.waitForFunction(() => window.lastTermiteFrame.rows === 11);
        assert.equal(await page.evaluate(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[10 * columns + 4].symbol;
        }), "C");
        await page.mouse.click(4 * 8 + 4, 8 * 16 + 8);
        await highlightedChoice("A");
        await page.keyboard.press("PageDown");
        await highlightedChoice("E");
        await page.keyboard.press("Home");
        await highlightedChoice("A");
        await page.setViewportSize({width: 128, height: 224});
        const highlightedTree = (symbol, column, row) => page.waitForFunction(([symbol, column, row]) => {
            const {cells, columns, rows} = window.lastTermiteFrame;
            const cell = cells[row * columns + column];
            return rows === 14 && cell.symbol === symbol && cell.bold;
        }, [symbol, column, row]);
        await page.waitForFunction(() => window.lastTermiteFrame.rows === 14);
        await page.mouse.click(2 * 8 + 4, 11 * 16 + 8);
        await highlightedTree("R", 2, 11);
        await page.keyboard.press("Space");
        await page.keyboard.press("ArrowDown");
        await highlightedTree("A", 4, 12);
        await page.keyboard.press("Shift+ArrowDown");
        await highlightedTree("B", 4, 13);
        await page.keyboard.press("Shift+ArrowLeft");
        await highlightedTree("R", 2, 11);
        await page.keyboard.press("PageDown");
        await highlightedTree("B", 4, 13);
        // A floating select near the bottom edge shifts its menu up over the anchor.
        await page.setViewportSize({width: 128, height: 272});
        const rowText = (row, column, length) => page.evaluate(([row, column, length]) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells.slice(row * columns + column, row * columns + column + length)
                .map((cell) => cell.symbol).join("");
        }, [row, column, length]);
        const frameRow = (row, column, text) => page.waitForFunction(([row, column, text]) => {
            const {cells, columns, rows} = window.lastTermiteFrame;
            return rows === 17 && cells.slice(row * columns + column, row * columns + column + text.length)
                .map((cell) => cell.symbol).join("") === text;
        }, [row, column, text]);
        await frameRow(14, 0, "▾ North");
        await frameRow(15, 0, "After");
        await page.mouse.click(1 * 8 + 4, 14 * 16 + 8);
        await frameRow(13, 4, "North");
        assert.deepEqual(await Promise.all([14, 15, 16].map((row) => rowText(row, 4, 5))),
            ["East ", "South", "West "]);
        // The disabled row stays open; an enabled row commits and restores the label beneath.
        await page.mouse.click(4 * 8 + 4, 14 * 16 + 8);
        await frameRow(14, 4, "East");
        await page.mouse.click(4 * 8 + 4, 15 * 16 + 8);
        await frameRow(14, 0, "▾ South");
        await frameRow(15, 0, "After");
        // Live keyboard search highlights without committing until Enter.
        await page.keyboard.press("Enter");
        await frameRow(16, 4, "West");
        await page.keyboard.type("we");
        await page.waitForFunction(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[16 * columns + 4].symbol === "W" && cells[16 * columns + 4].bold;
        });
        await page.keyboard.press("Enter");
        await frameRow(14, 0, "▾ West");
        // Consecutive clicks on the "After" label form one chain per cell, button and press.
        const clicks = () => [...trace.matchAll(/Click\(key=13, button=(\w+), count=(\d+)\)/g)]
            .map((match) => `${match[1]}${match[2]}`);
        const clickedTo = async (expected) => {
            const deadline = Date.now() + 5000;
            while (clicks().length < expected.length && Date.now() < deadline) {
                await new Promise((resolve) => setTimeout(resolve, 20));
            }
            assert.deepEqual(clicks(), expected);
        };
        const after = (column) => [column * 8 + 4, 15 * 16 + 8];
        await page.mouse.move(...after(1));
        for (let index = 0; index < 3; index++) {
            await page.mouse.down();
            await page.mouse.up();
        }
        await clickedTo(["Left1", "Left2", "Left3"]);
        await page.mouse.click(...after(2));
        await clickedTo(["Left1", "Left2", "Left3", "Left1"]);
        await page.mouse.down();
        await page.mouse.move(after(2)[0], 14 * 16 + 8);
        await page.mouse.up();
        await page.mouse.click(...after(2));
        await clickedTo(["Left1", "Left2", "Left3", "Left1", "Left1"]);
        await page.mouse.click(...after(2), {button: "right"});
        await page.mouse.click(...after(2));
        await clickedTo(["Left1", "Left2", "Left3", "Left1", "Left1", "Right1", "Left1"]);
        // A hover-triggered stylesheet transition settles on the hover color, then
        // samples intermediate colors on the session clock on its way back.
        const afterBackground = (expected) => page.waitForFunction((expected) => {
            const {cells, columns, rows} = window.lastTermiteFrame;
            const background = cells[15 * columns + 2].background;
            return rows === 17 && (typeof expected === "string"
                ? background === expected
                : !["#ff0000", "#008000"].includes(background));
        }, expected);
        await afterBackground("#ff0000");
        await page.mouse.move(4, 4);
        await afterBackground(null);
        await afterBackground("#008000");
        // Drag a text selection from the tab in the first label into the last,
        // skipping the widgets between them, then copy it on release.
        const selected = (row, column) => page.evaluate(([row, column]) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[row * columns + column].background === "#000080";
        }, [row, column]);
        await page.mouse.move(4 * 8 + 4, 3 * 16 + 8);
        await page.mouse.down();
        await page.mouse.move(3 * 8 + 4, 15 * 16 + 8);
        await page.waitForFunction(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[15 * columns + 2].background === "#000080";
        });
        await page.mouse.up();
        const copied = 'Copied("\\tOverlay\\nAft")';
        for (let attempt = 0; attempt < 50 && !trace.includes(copied); attempt += 1) {
            await new Promise((resolve) => setTimeout(resolve, 50));
        }
        assert.ok(trace.includes(copied), trace);
        assert.deepEqual(await Promise.all([[3, 3], [3, 4], [3, 8], [15, 0], [15, 2], [15, 3]]
            .map(([row, column]) => selected(row, column))), [false, true, true, true, true, false]);
        assert.equal(await rowText(15, 0, 5), "After");
        // A taller viewport reveals the progress bar: an 11-cell gradient track and its percentage.
        await page.setViewportSize({width: 128, height: 288});
        await page.waitForFunction(() => {
            const {cells, columns, rows} = window.lastTermiteFrame;
            return rows === 18 && cells.slice(16 * columns, 17 * columns)
                .map((cell) => cell.symbol).join("") === "━━━━━━╺━━━━  56%";
        });
        assert.deepEqual(await page.evaluate(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return [0, 5, 6].map((column) => cells[16 * columns + column].foreground);
        }), ["#660099", "#e50019", "#585858"]);
        // One more row reveals a styled tree label below the progress bar.
        await page.setViewportSize({width: 128, height: 304});
        await page.waitForFunction(() => window.lastTermiteFrame.rows === 19);
        // A click on the inline target of a styled tree label reports the text
        // activation first, then focuses the tree and moves its cursor.
        const styledColumn = await page.evaluate(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells.slice(17 * columns, 18 * columns).findIndex((cell) => cell.symbol === "界");
        });
        assert.ok(styledColumn >= 0, await rowText(17, 0, 16));
        assert.equal(await rowText(17, styledColumn + 2, 3), " go");
        assert.equal(await page.evaluate((column) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[17 * columns + column].bold;
        }, styledColumn), false);
        await page.mouse.click(styledColumn * 8 + 8, 17 * 16 + 8);
        const activated = "Widget(key=15, TextActivated { target: Action(81) })";
        const moved = "Widget(key=15, Cursor { item: Some(201) })";
        for (let attempt = 0; attempt < 50 && !trace.includes(moved); attempt += 1) {
            await new Promise((resolve) => setTimeout(resolve, 50));
        }
        assert.ok(trace.includes(activated) && trace.includes(moved), trace);
        assert.ok(trace.indexOf(activated) < trace.indexOf(moved), trace);
        await page.waitForFunction((column) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[17 * columns + column].symbol === "界" && cells[17 * columns + column].bold;
        }, styledColumn);
        // One more row reveals an integer field of at most four graphemes.
        // Rejected keys and paste keep its value, and each reports one restriction.
        await page.setViewportSize({width: 128, height: 320});
        await page.waitForFunction(() => window.lastTermiteFrame.rows === 20);
        const restrictions = () => [...trace.matchAll(/Restricted\(key=16\)/g)].length;
        const restrictedTo = async (count) => {
            for (let attempt = 0; attempt < 100 && restrictions() < count; attempt += 1) {
                await new Promise((resolve) => setTimeout(resolve, 20));
            }
            assert.equal(restrictions(), count, trace);
        };
        const fieldValue = (text) => page.waitForFunction((text) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells.slice(18 * columns, 18 * columns + 6).map((cell) => cell.symbol).join("") === text;
        }, text);
        await page.mouse.click(4, 18 * 16 + 8);
        await page.keyboard.type("-1a2.5");
        await fieldValue("-125  ");
        await restrictedTo(2);
        const pasteText = (text) => page.locator("#screen").evaluate((screen, text) => {
            const data = new DataTransfer();
            data.setData("text/plain", text);
            screen.dispatchEvent(new ClipboardEvent("paste", {clipboardData: data, bubbles: true}));
        }, text);
        await pasteText("9");
        await restrictedTo(3);
        await page.keyboard.press("Backspace");
        await fieldValue("-12   ");
        await pasteText("7x");
        await restrictedTo(4);
        await pasteText("7");
        await fieldValue("-127  ");
        assert.equal(restrictions(), 4);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified tab stops, mixed-color subcells, overlay routing, choice and tree navigation, the floating select, click chains, cross-widget text selection and copy, the gradient progress bar, styled label targets, a hover stylesheet transition and field input restrictions");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyTabTrack(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--tab-track"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 128, height: 64});
        await page.goto(url);
        const rows = (columns, expected) => page.waitForFunction(([columns, expected]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && expected.every(([row, column, text]) =>
                frame.cells.slice(row * columns + column, row * columns + column + text.length)
                    .map((cell) => cell.symbol).join("") === text);
        }, [columns, expected]);
        // Record each distinct track row painted while the indicator moves on the realtime clock.
        await page.evaluate(() => {
            window.trackRows = [];
            document.addEventListener("termite:frame", (event) => {
                const frame = event.detail.frame;
                const row = frame && frame.cells.slice(frame.columns, 2 * frame.columns)
                    .map((cell) => cell.symbol).join("");
                if (row && window.trackRows[window.trackRows.length - 1] !== row) {
                    window.trackRows.push(row);
                }
            }, true);
        });
        await rows(16, [[0, 0, " One |"], [1, 0, "╸━━━╺━━━━━━━━━━━"], [2, 0, "First"]]);
        assert.notEqual(await page.evaluate(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[columns + 1].foreground === cells[columns].foreground;
        }), true);
        // Clicking the partly visible label centers it and slides the indicator from off screen.
        await page.mouse.click(14 * 8 + 4, 8);
        await rows(16, [[0, 3, " | Three | Fo"], [1, 0, "━━━━━╸━━━━━╺━━━━"], [2, 0, "Third"]]);
        const slid = await page.evaluate(() => window.trackRows.slice());
        assert.ok(slid.some((row) => row !== "━━━━━╸━━━━━╺━━━━" && row !== "╸━━━╺━━━━━━━━━━━" &&
            row !== "━".repeat(16)), JSON.stringify(slid));
        await page.keyboard.press("End");
        await rows(16, [[0, 0, " | Three | Four "], [1, 0, "━━━━━━━━━━╸━━━━╺"], [2, 0, "Fourth"]]);
        // The track row selects the tab above it; the divider column leaves the selection.
        await page.mouse.click(1 * 8 + 4, 16 + 8);
        await page.mouse.click(5 * 8 + 4, 16 + 8);
        await rows(16, [[1, 0, "━━━━━╸━━━━━╺━━━━"], [2, 0, "Third"]]);
        // A narrower viewport recenters the active tab and moves the indicator at once.
        await page.setViewportSize({width: 96, height: 64});
        await rows(12, [[0, 0, "  | Three | "], [1, 0, "━━━╸━━━━━╺━━"], [2, 0, "Third"]]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified the animated tab track, active-tab reveal, track clicks and resize");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyChartPresentation(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--chart-presentation"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 208, height: 128});
        await page.goto(url);
        const rowIs = (columns, row, text) => page.waitForFunction(([columns, row, text]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && frame.cells.slice(row * columns, (row + 1) * columns)
                .map((cell) => cell.symbol || "").join("") === text;
        }, [columns, row, text]);
        const cell = (column, row) => page.evaluate(([column, row]) => {
            const {cells, columns} = window.lastTermiteFrame;
            const {symbol, foreground, width} = cells[row * columns + column];
            return {symbol, foreground, width};
        }, [column, row]);
        // The wide styled tick keeps two cells beside the overlay legend.
        await rowIs(26, 3, "│  │*******│⣿ cpu│*******│");
        await rowIs(26, 7, "└────────────────────────┘");
        assert.deepEqual(await cell(1, 2), {symbol: "高", foreground: "#800080", width: 2});
        assert.equal((await cell(14, 3)).foreground, "#c0c0c0");
        assert.equal((await cell(4, 3)).foreground, "#008080");
        assert.equal((await cell(3, 5)).foreground, "#808000");
        await rowIs(26, 6, "│   0                   1│");
        // Hiding the legend reveals the same plotted cells around it.
        await page.mouse.click(2 * 8 + 4, 8);
        await rowIs(26, 3, "│  │*********************│");
        await rowIs(26, 4, "│lo│⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│");
        await rowIs(26, 2, "│高│                  ⢀⣀⣀│");
        // A narrower viewport reprojects the same data into the smaller plot.
        await page.setViewportSize({width: 128, height: 128});
        await rowIs(16, 3, "│  │***********│");
        await rowIs(16, 2, "│高│         ⢀⣀│");
        await rowIs(16, 6, "│   0         1│");
        await page.mouse.click(2 * 8 + 4, 8);
        await rowIs(16, 3, "│  │**│⣿ cpu│**│");
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified chart presentation ticks, overlay legend toggling, dataset styles and resize");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyPlots(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--plots"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 144});
        await page.goto(url);
        const rowIs = (columns, row, text) => page.waitForFunction(([columns, row, text]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && frame.cells.slice(row * columns, (row + 1) * columns)
                .map((cell) => cell.symbol || "").join("") === text;
        }, [columns, row, text]);
        const cell = (column, row) => page.evaluate(([column, row]) => {
            const {cells, columns} = window.lastTermiteFrame;
            const {symbol, foreground, background} = cells[row * columns + column];
            return {symbol, foreground, background};
        }, [column, row]);
        // Stacked bars end in eighth blocks; a shared cell paints both series.
        await rowIs(24, 0, "4┤▂▂▂▂▂▂▂▂▂▂ ▅▅▅▅▅▅▅▅▅▅ ");
        await rowIs(24, 2, "0┤██████████ ██████████ ");
        await rowIs(24, 4, "     read      write    ");
        await rowIs(24, 5, "█ ok  █ err             ");
        assert.deepEqual(await cell(2, 0), {symbol: "▂", foreground: "#008000", background: "#800000"});
        assert.deepEqual(await cell(6, 5), {symbol: "█", foreground: "#800000", background: "#000000"});
        // Heatmap cells carry the scale as their background.
        assert.equal((await cell(2, 6)).background, "#440154");
        assert.equal((await cell(4, 6)).background, "#21918c");
        assert.equal((await cell(2, 7)).background, "#fde725");
        assert.equal((await cell(4, 7)).background, "#000000");
        // A narrower viewport narrows the bars and reprojects the stack.
        await page.setViewportSize({width: 112, height: 144});
        await rowIs(14, 0, "4┤▂▂▂▂▂ ▅▅▅▅▅ ");
        await rowIs(14, 1, " │█████ ▁▁▁▁▁ ");
        await rowIs(14, 4, "  read  write ");
        assert.deepEqual(await cell(8, 1), {symbol: "▁", foreground: "#008000", background: "#800000"});
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified stacked bar eighths, shared-cell colors, heatmap scale backgrounds and resize");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyLiveSeries(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--live-series"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 192});
        await page.goto(url);
        const rows = () => page.evaluate(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return Array.from({length: cells.length / columns}, (_, row) =>
                cells.slice(row * columns, (row + 1) * columns).map((cell) => cell.symbol || "").join(""));
        });
        const rowIs = (row, text) => page.waitForFunction(([row, text]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === 24 && frame.cells.slice(row * 24, (row + 1) * 24)
                .map((cell) => cell.symbol || "").join("") === text;
        }, [row, text]);
        // The big zero and the first point at the right edge of the followed axis.
        await rowIs(1, "███                     ");
        await rowIs(11, "  -8s                now");
        await rowIs(10, " └──────────────────────");
        const before = await rows();
        assert.equal(before[9], "0│                     *");
        // Each tick appends one point: the counter grows and the line slides left.
        for (let tick = 1; tick <= 3; tick += 1) {
            await page.mouse.click(1 * 8 + 4, 8);
            await page.waitForFunction((tick) => window.termiteFrames.filter(
                (event) => event.outcome.action === 82).length === tick, tick);
        }
        await rowIs(1, "███                     ");
        await rowIs(2, "  █                     ");
        const after = await rows();
        assert.notDeepEqual(after.slice(6, 10), before.slice(6, 10));
        assert.ok(after.slice(6, 10).some((row) => row.endsWith("*")), after.join("\n"));
        assert.deepEqual(after.slice(10), before.slice(10));
        const glyph = await page.evaluate(() => window.lastTermiteFrame.cells[24].foreground);
        assert.equal(glyph, "#00ff00");
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified live chart appends, the followed axis and big-digit text updates");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyChartAxes(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--chart-axes"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 240, height: 160});
        await page.goto(url);
        const rowIs = (columns, row, text) => page.waitForFunction(([columns, row, text]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && frame.cells.slice(row * columns, (row + 1) * columns)
                .map((cell) => cell.symbol || "").join("") === text;
        }, [columns, row, text]);
        const cell = (column, row) => page.evaluate(([column, row]) => {
            const {cells, columns} = window.lastTermiteFrame;
            const {symbol, foreground, background} = cells[row * columns + column];
            return {symbol, foreground, background};
        }, [column, row]);
        // Value ticks, the dashed threshold with its label, the band and the log second axis.
        await rowIs(30, 0, "100%┤                     ├1k ");
        await rowIs(30, 2, "    │╌╌╌╌╌╌╌╌╌╌●╌╌╌· SLO ╌├100");
        await rowIs(30, 7, "0%  ┤░░░░░░░░░░░░░░░░░░░░░├1  ");
        await rowIs(30, 9, "     0   2   4   6   8   10   ");
        assert.equal((await cell(6, 2)).foreground, "#ff0000");
        assert.equal((await cell(6, 7)).background, "#000080");
        // A narrower viewport resolves fewer ticks for the smaller plot.
        await page.setViewportSize({width: 160, height: 160});
        await rowIs(20, 2, "    │╌╌╌╌╌ SLO ╌├100");
        await rowIs(20, 9, "     0    5    10   ");
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified chart value ticks, threshold and band parts, the log second axis and resize");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifySummaryCharts(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--summary-charts"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 96, height: 160});
        await page.goto(url);
        const rowIs = (columns, row, text) => page.waitForFunction(([columns, row, text]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && frame.cells.slice(row * columns, (row + 1) * columns)
                .map((cell) => cell.symbol || "").join("") === text;
        }, [columns, row, text]);
        const cell = (column, row) => page.evaluate(([column, row]) => {
            const {cells, columns} = window.lastTermiteFrame;
            const {symbol, foreground} = cells[row * columns + column];
            return {symbol, foreground};
        }, [column, row]);
        // A hollow rising, a filled falling and a doji candle in green and red.
        await rowIs(12, 1, "│     █    │");
        await rowIs(12, 3, "║     █    ┼");
        assert.equal((await cell(0, 3)).foreground, "#008000");
        assert.equal((await cell(6, 3)).foreground, "#800000");
        // The half-block pie keeps its 2:1 aspect: eight columns for four rows,
        // with the first slice on the right.
        await rowIs(12, 6, "   ▄████▄   ");
        await rowIs(12, 9, "   ▀████▀   ");
        assert.equal((await cell(4, 7)).foreground, "#800080");
        assert.equal((await cell(8, 7)).foreground, "#008080");
        // A wider viewport moves the candles apart and recenters the pie.
        await page.setViewportSize({width: 160, height: 160});
        await rowIs(20, 3, "║         █        ┼");
        await rowIs(20, 6, "       ▄████▄       ");
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified candlestick bodies, the aspect-corrected pie and their reprojection on resize");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyLoadingCover(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--loading-cover"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 128, height: 128});
        await page.goto(url);
        const rows = (columns, expected) => page.waitForFunction(([columns, expected]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && expected.every(([row, text]) =>
                frame.cells.slice(row * columns, row * columns + text.length)
                    .map((cell) => cell.symbol).join("") === text);
        }, [columns, expected]);
        // Record each distinct styling of the cover's dots as the session clock advances.
        await page.evaluate(() => {
            window.coverPhases = new Set();
            document.addEventListener("termite:frame", (event) => {
                const frame = event.detail.frame;
                if (!frame || frame.columns !== 16) return;
                const dots = frame.cells.slice(16 + 3, 16 + 12);
                if (dots[0].symbol === "●") {
                    window.coverPhases.add(dots.map((cell) => `${cell.foreground}/${cell.bold}`).join(","));
                }
            }, true);
        });
        const dots = "   ● ● ● ● ●    ";
        await rows(16, [[0, " ".repeat(16)], [1, dots], [4, "Toggle"], [5, dots]]);
        await page.waitForFunction(() => window.coverPhases.size >= 2);
        // Typing and clicking over the cover reach nothing beneath it.
        const start = await page.evaluate(() => window.termiteFrames.length);
        await page.keyboard.type("x");
        await page.mouse.click(1 * 8 + 4, 8);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === null), start);
        assert.equal(await page.evaluate((start) => window.termiteFrames.slice(start)
            .some((event) => event.target === 4 || event.target === 5 || event.target === 2), start), false);
        // The outside toggle clears the cover and reveals the unchanged field.
        await page.mouse.click(1 * 8 + 4, 4 * 16 + 8);
        await rows(16, [[0, "abc "], [1, "row2"], [4, "Toggle"], [5, dots]]);
        // Covering again follows the box through a narrower viewport.
        await page.mouse.click(1 * 8 + 4, 4 * 16 + 8);
        await rows(16, [[0, " ".repeat(16)], [1, dots]]);
        await page.setViewportSize({width: 96, height: 128});
        await rows(12, [[0, " ".repeat(12)], [1, " ● ● ● ● ●  "], [4, "Toggle"], [5, " ● ● ● ● ●  "]]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified animated loading covers, blocked input, clearing and resize");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyScrollMotion(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--scroll-motion"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 128, height: 128});
        await page.goto(url);
        // Pair each routed pointer event with the frame drawn at the same clock reading.
        await page.evaluate(() => {
            window.scrollMotionPairs = [];
            document.addEventListener("termite:frame", (event) => {
                if (event.detail.routed) {
                    window.scrollMotionPairs.push({
                        routed: event.detail.routed,
                        frame: event.detail.frame || window.lastTermiteFrame,
                    });
                }
            }, true);
        });
        const firstRow = (text) => page.waitForFunction((text) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === 16 &&
                frame.cells.slice(0, 3).map((cell) => cell.symbol).join("") === text;
        }, text, {timeout: 15000});
        await firstRow("M01");
        await page.mouse.click(4, 16 + 8);
        await page.waitForFunction(() => window.scrollMotionPairs.some(({routed}) =>
            routed.input.kind === "pointer" && routed.input.pointer.up === "left"));
        const presses = await page.evaluate(() => window.scrollMotionPairs
            .filter(({routed}) => routed.input.kind === "pointer" && routed.input.pointer.down)
            .map(({routed, frame}) => [routed.target,
                frame.cells.slice(frame.columns, frame.columns + 3).map((cell) => cell.symbol).join("")]));
        assert.equal(presses.length, 1);
        // The press hits the row painted under it while the region is between offsets.
        assert.deepEqual(presses[0], [102, "M02"]);
        // The final row is painted before the six-second motion completes.
        await firstRow("M02");
        // The host reports completion from its dispatch, so keep routing pointer moves.
        const deadline = Date.now() + 10000;
        for (let step = 0; !/ScrollComplete/.test(trace); step += 1) {
            assert.ok(Date.now() < deadline, trace);
            const moved = await page.evaluate(() => window.scrollMotionPairs.length);
            await page.mouse.move(4, 40 + step % 2);
            await page.waitForFunction((moved) => window.scrollMotionPairs.slice(moved).some(({routed}) =>
                routed.input.kind === "pointer" && routed.input.pointer === "move"), moved);
            await new Promise((resolve) => setTimeout(resolve, 200));
        }
        await firstRow("M02");
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /ScrollComplete\(owner=60, action=91\)/);
        assert.equal(trace.match(/ScrollComplete/g).length, 1);
        console.log("Chromium verified timed scroll paint, pointer targets during motion and completion");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyStructuredList(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--structured-list"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    const traced = async (pattern) => {
        const deadline = Date.now() + 5000;
        while (!pattern.test(trace)) {
            assert.ok(Date.now() < deadline, `${pattern} missing from ${trace}`);
            await new Promise((resolve) => setTimeout(resolve, 20));
        }
    };
    const count = (pattern) => (trace.match(pattern) || []).length;
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 160, height: 112});
        await page.goto(url);
        const rows = (columns) => page.evaluate((columns) => {
            const frame = window.lastTermiteFrame;
            if (frame?.columns !== columns) return null;
            return Array.from({length: frame.rows}, (_, row) => frame.cells
                .slice(row * columns, (row + 1) * columns).map((cell) => cell.symbol).join("").trimEnd());
        }, columns);
        const waitForRows = async (columns, expected) => {
            await page.waitForFunction(([columns, expected]) => {
                const frame = window.lastTermiteFrame;
                if (frame?.columns !== columns) return false;
                return expected.every((text, row) => frame.cells
                    .slice(row * columns, (row + 1) * columns).map((cell) => cell.symbol).join("")
                    .trimEnd() === text);
            }, [columns, expected], {timeout: 5000}).catch(async (error) => {
                throw new Error(`${error.message}: ${JSON.stringify(await rows(columns))}`);
            });
        };
        const cell = (column, row) => page.evaluate(([column, row]) => {
            const frame = window.lastTermiteFrame;
            const cell = frame.cells[row * frame.columns + column];
            return [cell.symbol, cell.background, cell.foreground, cell.bold];
        }, [column, row]);
        // Measured items: a styled two-row item, a disabled row and an item with a button.
        await waitForRows(20, ["Alpha", "first detail text", "Beta off", "Gamma", "Below"]);
        const [heading, highlight] = await Promise.all([cell(0, 0), cell(0, 1)]);
        assert.equal(heading[3], true);
        assert.equal(heading[1], highlight[1]);
        assert.notEqual(heading[2], highlight[2]);
        const plain = (await cell(0, 3))[1];
        assert.notEqual(highlight[1], plain);
        // Down skips the disabled item and reveals the whole two-row cursor item.
        await page.keyboard.press("ArrowDown");
        await traced(/Cursor \{ item: Some\(3\) \}/);
        await waitForRows(20, ["first detail text", "Beta off", "Gamma", "Go", "Below"]);
        assert.equal((await cell(0, 2))[1], highlight[1]);
        assert.equal((await cell(0, 0))[1], plain);
        await page.keyboard.press("Enter");
        await traced(/Activated \{ item: 3 \}/);
        // The descendant button handles its click without activating its item.
        await page.mouse.click(4, 3 * 16 + 8);
        await traced(/Action\(77\)/);
        assert.equal(count(/Activated/g), 1);
        // The highlight is painted only while the list itself is focused.
        await page.waitForFunction(([plain]) => {
            const frame = window.lastTermiteFrame;
            return frame?.cells[2 * frame.columns].background === plain;
        }, [plain], {timeout: 5000});
        // The wheel over the descendant button still pans the list.
        await page.mouse.move(4, 3 * 16 + 8);
        await page.mouse.wheel(0, 80);
        await traced(/Scrolled \{ x: 0, y: 2 \}/);
        await waitForRows(20, ["Beta off", "Gamma", "Go", "Delta", "Below"]);
        await page.mouse.move(4, 2 * 16 + 8);
        await page.mouse.wheel(0, -80);
        await traced(/Scrolled \{ x: 0, y: 2 \}[\s\S]*Scrolled \{ x: 0, y: 1 \}/);
        await waitForRows(20, ["first detail text", "Beta off", "Gamma", "Go", "Below"]);
        // A click on the detail line activates the enclosing item and reveals it.
        await page.mouse.click(12, 8);
        await traced(/Activated \{ item: 1 \}/);
        await waitForRows(20, ["Alpha", "first detail text", "Beta off", "Gamma", "Below"]);
        // A click on the disabled item does nothing.
        await page.mouse.click(12, 2 * 16 + 8);
        await new Promise((resolve) => setTimeout(resolve, 200));
        assert.equal(count(/Activated/g), 2);
        // The wheel pans through measured rows and stops at the extent.
        for (let step = 0; step < 4; step += 1) {
            await page.mouse.move(12, 24);
            await page.mouse.wheel(0, 80);
        }
        await traced(/Scrolled \{ x: 0, y: 3 \}/);
        await waitForRows(20, ["Gamma", "Go", "Delta", "Epsilon", "Below"]);
        assert.equal(count(/Scrolled/g), 5);
        // Narrowing wraps the detail, so the first item grows and later items move down.
        // Home keeps the cursor on the first item but resumes cursor reveal.
        await page.keyboard.press("Home");
        await waitForRows(20, ["Alpha", "first detail text", "Beta off", "Gamma", "Below"]);
        await page.setViewportSize({width: 96, height: 112});
        await waitForRows(12, ["Alpha", "first detail", " text", "Beta off", "Below"]);
        await page.mouse.click(4, 2 * 16 + 8);
        await traced(/Activated \{ item: 1 \}[\s\S]*Activated \{ item: 1 \}/);
        await page.keyboard.press("ArrowDown");
        await traced(/Cursor \{ item: Some\(3\) \}[\s\S]*Cursor \{ item: Some\(3\) \}/);
        await waitForRows(12, [" text", "Beta off", "Gamma", "Go", "Below"]);
        // After narrowing, the wheel over the button pans the reflowed extent.
        await page.mouse.move(4, 3 * 16 + 8);
        await page.mouse.wheel(0, 80);
        await traced(/Scrolled \{ x: 0, y: 3 \}[\s\S]*Scrolled \{ x: 0, y: 3 \}/);
        await waitForRows(12, ["Beta off", "Gamma", "Go", "Delta", "Below"]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified structured list measurement, reflow, keys, item and descendant clicks, disabled rows, focus-only highlight and wheel over descendants");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyScrollAnchor(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--scroll-anchor"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 128, height: 96});
        await page.goto(url);
        const rowText = (row) => page.evaluate((row) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells.slice(row * columns, row * columns + 3).map((cell) => cell.symbol).join("");
        }, row);
        const rowShows = (row, text) => page.waitForFunction(([row, text]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === 16 && frame.cells.slice(row * 16, row * 16 + 3)
                .map((cell) => cell.symbol).join("") === text;
        }, [row, text], {timeout: 15000});
        const appended = async (rows, state) => {
            await page.mouse.click(4, 5 * 16 + 8);
            const deadline = Date.now() + 10000;
            while (!trace.includes(`Anchor(rows=${rows},`)) {
                assert.ok(Date.now() < deadline, trace);
                await new Promise((resolve) => setTimeout(resolve, 50));
            }
            assert.match(trace, new RegExp(`Anchor\\(rows=${rows}, [^)]*Some\\(${state}\\)\\)`));
        };
        await rowShows(0, "A04");
        await rowShows(4, "A08");
        // The anchored feed follows an appended row.
        await appended(9, "Following");
        await rowShows(4, "A09");
        await rowShows(0, "A05");
        // A wheel step away from the end releases the anchor and keeps the position.
        await page.mouse.move(4, 24);
        await page.mouse.wheel(0, -48);
        await page.waitForFunction(() => window.lastTermiteFrame.cells.slice(0, 3)
            .map((cell) => cell.symbol).join("") !== "A05");
        const released = await rowText(0);
        await appended(10, "Released");
        await rowShows(0, released);
        assert.equal(await rowText(0), released);
        // Wheeling back to the end resumes following.
        await page.mouse.move(4, 24);
        for (let step = 0; await rowText(4) !== "A10"; step += 1) {
            assert.ok(step < 10, await rowText(4));
            const frames = await page.evaluate(() => window.termiteFrames.length);
            await page.mouse.wheel(0, 48);
            await page.waitForFunction((frames) => window.termiteFrames.length > frames, frames);
        }
        await appended(11, "Following");
        await rowShows(4, "A11");
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log(`Chromium verified an anchored feed following appends, releasing at ${released} and resuming at the end`);
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyMaximize(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--maximize"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 96});
        await page.goto(url);
        const rows = (columns, expected) => page.waitForFunction(([columns, expected]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && expected.every(([row, text]) =>
                frame.cells.slice(row * columns, row * columns + text.length)
                    .map((cell) => cell.symbol).join("") === text);
        }, [columns, expected]);
        const blank = (width) => " ".repeat(width);
        await rows(24, [[0, "alpha       beta"], [1, "outside"], [2, "Label"], [3, "F5 Max  F6 Restore"]]);
        await page.mouse.click(4, 8);
        await page.keyboard.press("End");
        await page.keyboard.type("!");
        await rows(24, [[0, "alpha!      beta"]]);
        // The row is the nearest eligible ancestor of the focused field.
        await page.keyboard.press("F5");
        await rows(24, [[0, "alpha!      beta        "], [1, blank(24)], [4, blank(24)],
            [5, "F5 Max  F6 Restore"]]);
        // Tab cycles between the visible peers and never reaches the hidden field.
        await page.keyboard.press("Tab");
        await page.keyboard.type("x");
        await rows(24, [[0, "alpha!      betax"]]);
        await page.keyboard.press("Tab");
        await page.keyboard.type("y");
        await rows(24, [[0, "alpha!y     betax"], [1, blank(24)]]);
        // The hidden field's former cells belong to the maximized row.
        const start = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(4, 24);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === 11), start);
        assert.equal(await page.evaluate((start) => window.termiteFrames.slice(start)
            .some((event) => event.target === 13 || event.target === 14), start), false);
        await page.setViewportSize({width: 240, height: 80});
        await rows(30, [[0, "alpha!y        betax"], [1, blank(30)], [4, "F5 Max  F6 Restore"]]);
        // Restore keeps edits and the new size, and Tab reaches the outside field again.
        await page.keyboard.press("F6");
        await rows(30, [[0, "alpha!y        betax"], [1, "outside"], [2, "Label"], [3, "F5 Max"]]);
        await page.keyboard.press("Tab");
        await page.keyboard.press("Tab");
        await page.keyboard.type("z");
        await rows(30, [[1, "outsidez"]]);
        const footerBackground = (row, background) => page.waitForFunction(([row, background]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === 30 && frame.cells[row * 30].background === background;
        }, [row, background]);
        assert.equal(await page.evaluate(() => window.lastTermiteFrame.cells[3 * 30].background
            === "#445566"), false);
        // The field maximizes itself, the footer gains the maximized-view style,
        // and a real Escape restores the layout before any binding.
        await page.keyboard.press("F5");
        await rows(30, [[0, "outsidez" + blank(22)], [1, blank(30)], [4, "F5 Max  F6 Restore"]]);
        await footerBackground(4, "#445566");
        await page.keyboard.press("Escape");
        await rows(30, [[0, "alpha!y        betax"], [1, "outsidez"], [2, "Label"], [3, "F5 Max"]]);
        assert.equal(await page.evaluate(() => window.lastTermiteFrame.cells[3 * 30].background
            === "#445566"), false);
        await page.keyboard.type("!");
        await rows(30, [[1, "outsidez!"]]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified maximize and restore with live Tab, pointer, resize, Escape and retained edits");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifySplitPanes(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--split-panes"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 96});
        await page.goto(url);
        const columns = 24;
        const rows = (expected) => page.waitForFunction(([columns, expected]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && expected.every(([row, text]) =>
                frame.cells.slice(row * columns, row * columns + text.length)
                    .map((cell) => cell.symbol).join("") === text);
        }, [columns, expected]);
        const foreground = (column, color) => page.waitForFunction(([columns, column, color]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && frame.cells[column].foreground === color;
        }, [columns, column, color]);
        const cursor = (shape) => page.waitForFunction((shape) =>
            document.querySelector("#screen").style.cursor === shape, shape);
        // Cells are 8 by 16 pixels; the divider starts in column 9.
        const at = (column, row) => [column * 8 + 4, row * 16 + 8];
        await rows([[0, "Left     \u2502Right"], [3, "         \u2503"]]);
        await foreground(9, "#00ff00");
        // Hovering the divider shows the resize cursor and the hover part.
        await page.mouse.move(...at(9, 1));
        await cursor("ew-resize");
        await foreground(9, "#0000ff");
        // The button beside the divider keeps its own pointer.
        await page.mouse.move(...at(18, 1));
        await cursor("pointer");
        await foreground(9, "#00ff00");
        // A captured drag follows the pointer over the right pane and reports once on release.
        await page.mouse.move(...at(9, 2));
        await page.mouse.down();
        await foreground(9, "#ff0000");
        await page.mouse.move(...at(12, 4), {steps: 3});
        await rows([[0, "Left        \u2502Right"]]);
        await foreground(12, "#ff0000");
        await cursor("ew-resize");
        assert.equal(trace.includes("SplitResized"), false, trace);
        await page.mouse.move(...at(14, 5), {steps: 2});
        await page.mouse.up();
        await rows([[0, "Left          \u2502Right"]]);
        const resized = async (text) => {
            const deadline = Date.now() + 5000;
            while (!trace.includes(text) && Date.now() < deadline) {
                await new Promise((resolve) => setTimeout(resolve, 20));
            }
            assert.ok(trace.includes(text), trace);
        };
        await resized("SplitResized { sizes: [14, 9], collapsed: [false, false] }");
        assert.equal(trace.match(/SplitResized/g).length, 1, trace);
        // A double click on the divider collapses the left pane, and another expands it.
        await page.mouse.dblclick(...at(14, 1));
        await rows([[0, "\u2502Right"], [3, "\u25b8"]]);
        await resized("SplitResized { sizes: [0, 23], collapsed: [true, false] }");
        await page.mouse.dblclick(...at(0, 1));
        await rows([[0, "Left          \u2502Right"]]);
        // Clicks beside the divider still reach the button.
        await page.mouse.click(...at(20, 0));
        await page.waitForFunction(() => window.termiteFrames.some((event) =>
            event.input.kind === "pointer" && event.outcome.action === 5));
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified split divider hover, cursor, captured drag, release event, double-click collapse and pass-through clicks");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyChartInteraction(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--chart-interaction"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 168, height: 128});
        await page.goto(url);
        const columns = 21;
        const rows = (expected) => page.waitForFunction(([columns, expected]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && expected.every(([row, text]) =>
                frame.cells.slice(row * columns, (row + 1) * columns)
                    .map((cell) => cell.symbol).join("") === text);
        }, [columns, expected]);
        const traced = async (text) => {
            const deadline = Date.now() + 5000;
            while (!trace.includes(text) && Date.now() < deadline) {
                await new Promise((resolve) => setTimeout(resolve, 20));
            }
            assert.ok(trace.includes(text), trace);
        };
        // Cells are 8 by 16 pixels; the plot starts after a two-cell gutter.
        const at = (column, row) => [column * 8 + 4, row * 16 + 8];
        await rows([[0, "4│        ···        "], [6, "  0                 8"]]);
        // Hovering X 4 draws the guide, the cursor point and the tooltip.
        await page.mouse.move(...at(11, 2));
        await rows([
            [0, "4│        ·◆·┌──────┐"],
            [1, " │  ●   ·· ┊ │x 4   │"],
            [2, " │    ··   ┊ │›· a 4│"],
        ]);
        assert.equal(await page.evaluate(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[11].foreground;
        }), "#ff0000");
        await traced("ChartCursor { cursor: Some(ChartCursor { series: 0, index: 2, x: 4.0, y: 4.0 }) }");
        // Leaving the chart hides the crosshair because the button keeps focus.
        await page.mouse.move(...at(1, 7));
        await rows([[0, "4│        ···        "]]);
        // The wheel zooms around the pointer and regenerates the X ticks.
        await page.mouse.move(...at(11, 3));
        await page.mouse.wheel(0, -100);
        await rows([[6, "  1                 7"]]);
        await traced("ChartView { view: ChartView { x_min: 1.0, x_max: 7.0, y_min: 0.0, y_max: 4.0 }, zoomed: true }");
        // A drag pans with capture and reports the view once on release.
        await page.mouse.move(...at(6, 3));
        await page.mouse.down();
        await page.mouse.move(...at(10, 7), {steps: 3});
        await rows([[6, "  0                 6"]]);
        assert.equal(trace.match(/zoomed: /g).length, 1, trace);
        await page.mouse.up();
        await traced("ChartView { view: ChartView { x_min: 0.0, x_max: 6.0, y_min: 0.0, y_max: 4.0 }, zoomed: true }");
        assert.equal(trace.match(/zoomed: /g).length, 2, trace);
        // The click focused the chart, so Home restores the authored range.
        await page.keyboard.press("Home");
        await rows([[6, "  0                 8"]]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified chart hover crosshair and tooltip, leave, wheel zoom, captured drag pan with one release event and keyboard reset");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyKeymaps(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--keymaps"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 240, height: 64});
        await page.goto(url);
        const footer = (text) => page.waitForFunction((text) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === 30 && frame.cells.slice(30, 30 + text.length)
                .map((cell) => cell.symbol).join("") === text;
        }, text);
        const press = async (key) => {
            const start = await page.evaluate(() => window.termiteFrames.length);
            await page.keyboard.press(key);
            await page.waitForFunction((start) => window.termiteFrames.slice(start)
                .some((event) => event.input.kind === "key" && event.input.phase === "press"), start);
            return page.evaluate((start) => window.termiteFrames.slice(start)
                .filter((event) => event.input.kind === "key" && event.input.phase === "press")
                .map((event) => event.outcome.action ?? null), start);
        };
        await footer("F1 Ring  F3 Remap");
        assert.deepEqual(await press("F1"), [96]);
        // F3 installs the keymap; only F2 reaches the identified binding afterwards.
        assert.deepEqual(await press("F3"), [95]);
        await footer("F2 Ring  F3 Remap");
        assert.deepEqual(await press("F1"), [null]);
        assert.deepEqual(await press("F2"), [96]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified keymap dispatch and footer hints for a remapped binding");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

// The page's input-method textarea (text package D.6): it follows the frame
// caret, takes the focus while a field or editor is focused, and maps
// composition events, beforeinput text and multi-scalar keys to `compose`
// and `text` inputs while keys that belong to the input method stay local.
async function verifyComposition(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--composition"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 160, height: 80});
        await page.goto(url);
        const row = (index) => page.evaluate((index) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells.slice(index * columns, (index + 1) * columns).map((cell) => cell.symbol).join("");
        }, index);
        const showsRow = (index, text) => page.waitForFunction(([index, text]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === 20 && frame.cells.slice(index * 20, (index + 1) * 20)
                .map((cell) => cell.symbol).join("").startsWith(text);
        }, [index, text]);
        const caretAt = (caret) => page.waitForFunction((caret) =>
            JSON.stringify(window.lastTermiteFrame?.caret ?? null) === JSON.stringify(caret), caret);
        const composerState = () => page.evaluate(() => {
            const composer = document.querySelector("#screen textarea.composer");
            return {
                focused: document.activeElement === composer,
                screen: document.activeElement === document.querySelector("#screen"),
                left: composer.style.left, top: composer.style.top, width: composer.style.width,
                hidden: composer.getAttribute("aria-hidden"), value: composer.value,
            };
        });
        // Routed inputs since `start`, without key releases (key phases are on).
        const inputs = (start) => page.evaluate((start) => window.termiteFrames.slice(start)
            .map((event) => event.input).filter((input) => input.phase !== "release"), start);
        const mark = () => page.evaluate(() => window.termiteFrames.length);
        // Dispatch one event on the textarea; returns whether the page cancelled it.
        const fire = (type, init) => page.evaluate(([type, init]) => {
            const composer = document.querySelector("#screen textarea.composer");
            const options = {bubbles: true, cancelable: true, ...init};
            const event = type.startsWith("composition") ? new CompositionEvent(type, options)
                : type === "keydown" || type === "keyup" ? new KeyboardEvent(type, options)
                    : new InputEvent(type, options);
            return !composer.dispatchEvent(event);
        }, [type, init]);
        const committed = (start) => page.waitForFunction((start) =>
            window.termiteFrames.slice(start).some((event) =>
                event.input.kind === "compose" && event.input.phase === "commit"), start);

        // The focused field's caret is after "ab"; the textarea sits on it and has the focus.
        await showsRow(0, "ab");
        await caretAt({column: 2, row: 0, width: 1});
        await page.waitForFunction(() =>
            document.activeElement === document.querySelector("#screen textarea.composer"));
        assert.deepEqual(await composerState(), {
            focused: true, screen: false, left: "16px", top: "0px", width: "8px",
            hidden: "true", value: "",
        });

        // Japanese: kana in the preedit, then converted to kanji and committed.
        let start = await mark();
        assert.equal(await fire("compositionstart", {data: ""}), false);
        // Keys during the composition belong to the input method.
        assert.equal(await fire("keydown", {key: "k", isComposing: true}), false);
        assert.equal(await fire("keydown", {key: "Process"}), false);
        await fire("compositionupdate", {data: "か"});
        await showsRow(0, "abか");
        await fire("compositionupdate", {data: "漢字"});
        await showsRow(0, "ab漢字");
        await caretAt({column: 6, row: 0, width: 1});
        await page.waitForFunction(() =>
            document.querySelector("#screen textarea.composer").style.left === "48px");
        // The preedit cells carry the underline; the value has no preedit.
        assert.equal(await page.evaluate(() =>
            window.lastTermiteFrame.cells[2].attributes?.underline), "single");
        await fire("compositionend", {data: "漢字"});
        await committed(start);
        await page.keyboard.type("x");
        await showsRow(0, "ab漢字x");
        assert.equal(await page.evaluate(() =>
            window.lastTermiteFrame.cells[2].attributes?.underline ?? "none"), "none");
        assert.deepEqual((await inputs(start)).map((input) => input.kind === "key"
            ? `key ${input.key.character}` : `${input.kind} ${input.phase} ${input.text ?? ""}`), [
            "compose start ",
            "compose update か",
            "compose update 漢字",
            "compose commit 漢字",
            "key x",
        ]);
        assert.ok((await page.evaluate((start) => window.termiteFrames.slice(start)
            .every((event) => event.target === 2), start)));

        // A caret inside the composition follows the textarea selection, as a byte offset.
        start = await mark();
        await fire("compositionstart", {data: ""});
        await fire("compositionupdate", {data: "かな"});
        await page.evaluate(() => {
            const composer = document.querySelector("#screen textarea.composer");
            composer.value = "かな";
            composer.setSelectionRange(1, 1);
        });
        await fire("input", {inputType: "insertCompositionText", data: "かな", isComposing: true});
        await caretAt({column: 9, row: 0, width: 2});
        // The input method cancels: an empty commit drops the preedit.
        await fire("compositionend", {data: ""});
        await committed(start);
        await showsRow(0, "ab漢字x ");
        assert.deepEqual((await inputs(start)).slice(1), [
            {kind: "compose", phase: "update", text: "かな"},
            {kind: "compose", phase: "update", text: "かな", caret: 3},
            {kind: "compose", phase: "commit"},
        ]);
        assert.equal((await composerState()).value, "");

        // A dead key stays local; its result arrives as beforeinput text.
        start = await mark();
        assert.equal(await fire("keydown", {key: "Dead", code: "Quote"}), false);
        assert.equal(await fire("beforeinput", {inputType: "insertText", data: "é"}), true);
        // A key that types several scalars arrives as one text input.
        assert.equal(await fire("keydown", {key: "🇧🇷"}), true);
        assert.equal(await fire("keyup", {key: "🇧🇷"}), false);
        // Text without a key (emoji picker, dictation) and a virtual keyboard's delete.
        await page.keyboard.insertText("👍🏽");
        await showsRow(0, "ab漢字xé🇧🇷👍🏽");
        assert.equal(await fire("beforeinput", {inputType: "deleteContentBackward"}), true);
        await showsRow(0, "ab漢字xé🇧🇷 ");
        assert.deepEqual(await inputs(start), [
            {kind: "text", text: "é"},
            {kind: "text", text: "🇧🇷"},
            {kind: "text", text: "👍🏽"},
            {kind: "key", key: "backspace", phase: "press",
                modifiers: {alt: false, control: false, hyper: false, meta: false, shift: false, super_key: false}},
        ]);
        assert.equal((await composerState()).value, "");

        // Chromium's own input-method path (DevTools Input.imeSetComposition).
        const devtools = await page.context().newCDPSession(page);
        start = await mark();
        await devtools.send("Input.imeSetComposition", {text: "に", selectionStart: 1, selectionEnd: 1});
        await showsRow(0, "ab漢字xé🇧🇷に");
        await devtools.send("Input.insertText", {text: "二"});
        await showsRow(0, "ab漢字xé🇧🇷二");
        await committed(start);
        assert.deepEqual((await inputs(start)).map((input) => `${input.kind} ${input.phase}`)
            .filter((entry, index, all) => all.indexOf(entry) === index),
        ["compose start", "compose update", "compose commit"]);
        await devtools.detach();

        // A focused button has no caret: the keyboard focus returns to the screen.
        start = await mark();
        await page.keyboard.press("Tab");
        await page.waitForFunction(() => window.lastTermiteFrame.caret === undefined &&
            document.activeElement === document.querySelector("#screen"));
        // Tab again: the soft-wrapped document takes the caret and the textarea the focus.
        await page.keyboard.press("Tab");
        await caretAt({column: 0, row: 2, width: 1});
        await page.waitForFunction(() =>
            document.activeElement === document.querySelector("#screen textarea.composer"));
        await fire("compositionstart", {data: ""});
        await fire("compositionupdate", {data: "あいうえおかきくけこ"});
        // Nineteen cells per row (one is kept for the caret): the preedit wraps.
        await showsRow(2, "あいうえおかきくけ");
        await showsRow(3, "こ");
        await caretAt({column: 2, row: 3, width: 1});
        await page.waitForFunction(() =>
            document.querySelector("#screen textarea.composer").style.top === "48px");
        await fire("compositionend", {data: "あいうえおかきくけこ"});
        await committed(start);
        // Moving between the screen and the textarea never reported a terminal blur.
        assert.ok(await page.evaluate(() => window.termiteFrames.every((event) =>
            event.input.kind !== "terminal_focus" || event.input.focused)));
        assert.equal(await row(1), "Go                  ");

        // Losing the focus in the middle of a composition cancels it.
        start = await mark();
        await fire("compositionstart", {data: ""});
        await fire("compositionupdate", {data: "ね"});
        await showsRow(3, "こね");
        await page.evaluate(() => document.querySelector("#screen textarea.composer").blur());
        await page.waitForFunction((start) => window.termiteFrames.slice(start)
            .some((event) => event.input.kind === "terminal_focus"), start);
        await page.waitForFunction(() => window.lastTermiteFrame.cells[62].symbol === " ");
        assert.deepEqual((await inputs(start)).map((input) => input.phase ?? input.kind),
            ["start", "update", "cancel", "terminal_focus"]);

        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium input-method textarea: caret following, synthetic and DevTools composition, dead keys, beforeinput text, multi-scalar keys and focus hand-over verified");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyWidgetParts(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--widget-parts"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 128});
        await page.goto(url);
        const columns = 24;
        const frameMatches = (expected) => page.waitForFunction(([columns, expected]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && expected.every(([column, row, key, value]) =>
                frame.cells[row * columns + column][key] === value);
        }, [columns, expected]);
        const rows = (expected) => page.waitForFunction(([columns, expected]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && expected.every(([row, text]) =>
                frame.cells.slice(row * columns, row * columns + text.length)
                    .map((cell) => cell.symbol).join("") === text);
        }, [columns, expected]);
        // The separator paints its own part across the row without changing the option rows.
        await rows([[0, "f(a)"], [1, "b"], [2, "[ ] A"], [3, "─".repeat(columns)], [4, "[ ] B"]]);
        await frameMatches([[0, 3, "foreground", "#ff0000"], [23, 1, "background", "#008000"]]);
        // Real keys move the caret onto "(": the line part follows and both brackets match.
        await page.keyboard.press("ArrowUp");
        await page.keyboard.press("Home");
        await page.keyboard.press("ArrowRight");
        await frameMatches([[23, 0, "background", "#008000"],
            [3, 0, "foreground", "#0000ff"]]);
        assert.notEqual(await page.evaluate(() => window.lastTermiteFrame.cells[24 + 23].background),
            "#008000");
        // Hovering the editor applies its :hover line, and leaving restores it.
        await page.mouse.move(100, 8);
        await frameMatches([[23, 0, "background", "#800000"]]);
        await page.mouse.move(100, 72);
        await frameMatches([[23, 0, "background", "#008000"]]);
        // A click on the separator row selects nothing; a click on B selects it.
        let start = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(12, 56);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === 3), start);
        assert.equal(await page.evaluate(() => window.lastTermiteFrame.cells.slice(48, 53)
            .map((cell) => cell.symbol).join("") + window.lastTermiteFrame.cells.slice(96, 101)
            .map((cell) => cell.symbol).join("")), "[ ] A[ ] B");
        start = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(12, 72);
        await rows([[4, "[x] B"]]);
        await frameMatches([[1, 4, "foreground", "#00ff00"], [0, 3, "symbol", "─"]]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified widget part paint for editor line, bracket and hover, separator rows and selected indicators");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyImages(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--images"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 160, height: 96});
        await page.goto(url);
        // The real image is drawn over its cells, fitted and clipped in pixels.
        const layer = page.locator("#screen .image-layer");
        const geometry = () => layer.evaluate((element) => {
            const image = element.querySelector("img");
            return {
                clip: [element.style.left, element.style.top, element.style.width, element.style.height],
                image: [image.style.left, image.style.top, image.style.width, image.style.height],
                alt: image.alt, loaded: image.complete && image.naturalWidth,
                source: image.src.slice(0, 22),
            };
        });
        await page.waitForFunction(() => document.querySelector("#screen .image-layer img")?.naturalWidth === 4);
        // 20x6 cells: a button row, then a 20x5 image area of 160x80 pixels.
        assert.deepEqual(await geometry(), {
            clip: ["0px", "16px", "160px", "80px"], image: ["40px", "0px", "80px", "80px"],
            alt: "Quadrants", loaded: 4, source: "data:image/png;base64,",
        });
        // The image pixels are painted: sample the red quadrant on screen.
        const red = await page.evaluate(async () => {
            const image = document.querySelector("#screen .image-layer img");
            const canvas = document.createElement("canvas");
            canvas.width = 4; canvas.height = 4;
            const context = canvas.getContext("2d");
            context.drawImage(image, 0, 0);
            return Array.from(context.getImageData(0, 0, 1, 1).data);
        });
        assert.deepEqual(red, [255, 0, 0, 255]);
        const box = await page.locator("#screen .image-layer img").boundingBox();
        assert.deepEqual([box.x, box.y, box.width, box.height], [40, 16, 80, 80]);

        // Resizing the page lays the image out again: 30x8 cells give a 30x7 area.
        await page.setViewportSize({width: 240, height: 128});
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 30 &&
            document.querySelector("#screen .image-layer")?.style.width === "240px");
        assert.deepEqual((await geometry()).image, ["64px", "0px", "112px", "112px"]);
        assert.deepEqual((await geometry()).clip, ["0px", "16px", "240px", "112px"]);

        // Covering one cell withdraws the layer; the cell fallback shows instead.
        await page.locator("#screen").focus();
        await page.keyboard.press("Enter");
        await page.waitForFunction(() => !document.querySelector("#screen .image-layer"));
        await page.waitForFunction(() => {
            const frame = window.lastTermiteFrame;
            return frame.cells.slice(2 * 30 + 1, 2 * 30 + 3).map((cell) => cell.symbol).join("") === "!!" &&
                frame.cells.some((cell) => cell.symbol === "█" || cell.symbol === "▀");
        });
        await page.keyboard.press("Enter");
        await layer.waitFor();
        assert.deepEqual((await geometry()).image, ["64px", "0px", "112px", "112px"]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified the image layer, its fit, resize relayout and withdrawal under a cover");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyBreakpoints(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--breakpoints"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 240, height: 64});
        await page.goto(url);
        // Each viewport size selects one class per axis before the frame is laid out.
        const rows = (columns, expected) => page.waitForFunction(([columns, expected]) => {
            const frame = window.lastTermiteFrame;
            return frame?.columns === columns && expected.every((text, row) =>
                frame.cells.slice(row * columns, row * columns + text.length)
                    .map((cell) => cell.symbol).join("") === text);
        }, [columns, expected]);
        await rows(30, ["Side    Main", "            "]);
        await page.setViewportSize({width: 160, height: 64});
        await rows(20, ["Main        ", "            "]);
        await page.setViewportSize({width: 160, height: 128});
        await rows(20, ["            ", "Main        "]);
        await page.setViewportSize({width: 240, height: 128});
        await rows(30, ["Side        ", "        Main"]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified breakpoint classes across viewport resizes");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyDeferredMount(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--deferred-mount"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 240, height: 96});
        await page.goto(url);
        const row = (view, index) => view.slice(index * 30, index * 30 + 30).trimEnd();
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 30 &&
            window.lastTermiteFrame.cells.slice(150, 152).map((cell) => cell.symbol).join("") === "s3");
        const views = await page.evaluate(() => window.termiteViews);
        // The first frame leaves out the deferred button and every staged child.
        assert.deepEqual([0, 1, 2].map((index) => row(views[0], index)), ["Ready", "Tail", ""]);
        const first = (text, index) => views.findIndex((view) => row(view, index) === text);
        const lazy = first("Lazy", 1);
        const stages = [["s1", 3], ["s2", 4], ["s3", 5]].map(([text, index]) => first(text, index));
        assert.ok(lazy > 0, views.slice(0, 3));
        assert.equal(stages[0], lazy, "the first staged child mounts with the deferred button");
        assert.ok(stages[0] < stages[1] && stages[1] < stages[2], stages);
        // Each later child waits for at least one more frame on the live clock.
        assert.equal(row(views[stages[1] - 1], 4), "");
        assert.equal(row(views[stages[2] - 1], 5), "");
        const start = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(12, 24);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === 3), start);
        // The press reaches the page before the release activates the button,
        // so wait for the host's action before disconnecting.
        await new Promise((resolve, reject) => {
            const check = () => {
                if (/Action\(61\)/.test(trace)) {
                    host.stderr.off("data", check);
                    resolve();
                }
            };
            AbortSignal.timeout(15000).addEventListener("abort", () => {
                host.stderr.off("data", check);
                reject(new Error(`no Action(61) from the deferred button: ${trace}`));
            });
            host.stderr.on("data", check);
            check();
        });
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /Action\(61\)/);
        console.log("Chromium verified deferred and staged mounts across live frames and pointer input");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifySystemCommands(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--system-commands"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 320, height: 128});
        await page.goto(url);
        const textAt = (column, row, text) => page.waitForFunction(([column, row, text]) => {
            const frame = window.lastTermiteFrame;
            const start = row * frame?.columns + column;
            return frame?.columns === 40 && frame.cells.slice(start, start + text.length)
                .map((cell) => cell.symbol).join("") === text;
        }, [column, row, text]);
        await textAt(0, 0, "Edit");
        // Ctrl+C names the quit binding in a toast instead of quitting.
        const start = await page.evaluate(() => window.termiteFrames.length);
        await page.keyboard.press("Control+c");
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "key" && event.input.modifiers.control && event.outcome.kind === "updated"),
        start);
        await textAt(20, 5, "\u258c Press Ctrl+q to");
        assert.equal(await page.evaluate((start) => window.termiteFrames.slice(start).some((event) =>
            event.outcome.kind === "quit"), start), false);
        // The Keys command docks the help panel over the right edge.
        await page.keyboard.press("F2");
        await textAt(10, 0, "\u258f Edit guide");
        await textAt(10, 2, "\u258f F2 Keys");
        assert.equal(await page.evaluate(() => {
            const frame = window.lastTermiteFrame;
            return frame.cells[12].bold && !frame.cells[17].bold;
        }), true);
        // The panel does not take input from the button it covers.
        const before = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(14 * 8 + 4, 1 * 16 + 8);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === 4 && event.outcome.action === 40), before);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /SystemCommand\(Some\(HelpPanel\(true\)\)\)/);
        console.log("Chromium verified the interrupt quit hint, the Keys help panel and its input transparency");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyItemGrid(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--item-grid"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        const textAt = (columns, column, row, text) => page.waitForFunction(([columns, column, row, text]) => {
            const frame = window.lastTermiteFrame;
            const start = row * columns + column;
            return frame?.columns === columns && frame.cells.slice(start, start + text.length)
                .map((cell) => cell.symbol).join("") === text;
        }, [columns, column, row, text]);
        await page.setViewportSize({width: 208, height: 128});
        await page.goto(url);
        // 26 columns hold two columns of 13, and the two-line item sets the first row.
        await textAt(26, 13, 0, "Two");
        await textAt(26, 13, 1, "lines");
        await textAt(26, 13, 2, "I3");
        await textAt(26, 0, 4, "After");
        // The button stretches to the row, so its second row takes the click.
        let start = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(12, 24);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === 11), start);
        // A wider viewport fits three columns of at least 10.
        await page.setViewportSize({width: 248, height: 128});
        await textAt(31, 10, 0, "Two");
        await textAt(31, 0, 2, "I3");
        await textAt(31, 0, 3, "After");
        start = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(172, 8);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === 13), start);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /Action\(71\)/);
        console.log("Chromium verified item grid columns following the viewport width, stretched rows and pointer targets");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyEditorDecorations(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--editor-decorations"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 160, height: 64});
        await page.goto(url);
        await page.evaluate(() => {
            window.editorReplies = [];
            document.addEventListener("termite:frame", (event) => {
                if (event.detail.routed) window.editorReplies.push(event.detail);
            }, true);
        });
        const background = (column, row) => page.evaluate(([column, row]) =>
            window.lastTermiteFrame.cells[row * 20 + column].background, [column, row]);
        const until = (column, row, color) => page.waitForFunction(([column, row, color]) =>
            window.lastTermiteFrame.cells[row * 20 + column].background === color,
        [column, row, color], {timeout: 3000});
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 20 &&
            window.lastTermiteFrame.cells.slice(0, 6).map((cell) => cell.symbol).join("") === "f(x) {");
        // A press on the opening brace places the caret there and matches the closing one.
        await page.mouse.click(5 * 8 + 4, 8);
        await page.waitForFunction(() => {
            const {cells} = window.lastTermiteFrame;
            return cells[20].background !== cells[40].background && cells[19].background !== cells[40].background;
        });
        const [line, bracket, plain] = [await background(19, 0), await background(0, 1), await background(0, 2)];
        assert.equal(await background(0, 0), line);
        assert.equal(await background(1, 1), plain);
        assert.notEqual(line, bracket);
        // The caret alternates on the session clock while the page only sends heartbeats.
        await until(5, 0, bracket);
        await page.waitForFunction(([line, bracket, plain]) => {
            const color = window.lastTermiteFrame.cells[5].background;
            return ![line, bracket, plain].includes(color);
        }, [line, bracket, plain], {timeout: 3000});
        const caret = await background(5, 0);
        await until(5, 0, bracket);
        // A key press restarts the blink, so its reply shows the caret.
        const start = await page.evaluate(() => window.editorReplies.length);
        await page.keyboard.press("ArrowLeft");
        await page.waitForFunction((start) => window.editorReplies.slice(start).some((reply) =>
            reply.routed.input.kind === "key" && reply.frame), start);
        assert.equal(await page.evaluate((start) => window.editorReplies.slice(start)
            .find((reply) => reply.routed.input.kind === "key" && reply.frame)
            .frame.cells[4].background, start), caret);
        assert.equal(await background(5, 0), line);
        assert.equal(await background(0, 1), plain);
        // The filled part of the cursor line still routes presses to the editor.
        const clicks = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(16 * 8 + 4, 8);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === 1), clicks);
        await until(6, 0, caret);
        assert.equal(await page.evaluate(() =>
            window.lastTermiteFrame.cells.slice(0, 20).map((cell) => cell.symbol).join("").trimEnd()), "f(x) {");
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified the editor cursor line, bracket matching, caret blink on the session clock, restart on input and unchanged pointer targets");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyNotifications(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--notifications"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 128});
        await page.goto(url);
        const textAt = (columns, column, row, text) => page.waitForFunction(([columns, column, row, text]) => {
            const frame = window.lastTermiteFrame;
            const start = row * columns + column;
            return frame?.columns === columns && frame.cells.slice(start, start + text.length)
                .map((cell) => cell.symbol).join("") === text;
        }, [columns, column, row, text]);
        await textAt(24, 0, 6, "Button 6 ...............");
        // The newest toast sits in the lower-right corner over the buttons.
        await page.keyboard.press("F5");
        await textAt(24, 12, 5, "▌ Hi       ");
        await textAt(24, 12, 6, "▌ ok       ");
        await textAt(24, 0, 6, "Button 6 ...");
        const start = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.click(14 * 8 + 4, 6 * 16 + 8);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.input.kind === "pointer" && event.target === null && event.outcome.action === 7), start);
        await textAt(24, 0, 6, "Button 6 ...............");
        assert.equal(await page.evaluate((start) => window.termiteFrames.slice(start).some((event) =>
            event.target === 16 || event.outcome.action === 106), start), false);
        // The first button keeps focus through the toast click.
        await page.keyboard.press("Enter");
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((event) =>
            event.outcome.action === 100), start);
        // A short notification expires on the refresh heartbeat without input.
        await page.keyboard.press("F6");
        await textAt(24, 12, 6, "▌ brief    ");
        await textAt(24, 0, 6, "Button 6 ...............");
        // Resizing recomputes the toast placement and width.
        await page.keyboard.press("F5");
        await textAt(24, 12, 5, "▌ Hi       ");
        await page.setViewportSize({width: 240, height: 128});
        await textAt(30, 15, 5, "▌ Hi          ");
        await textAt(30, 0, 5, "Button 5 ......");
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /NotificationClick\(id=1, target=Some\(Action\(7\)\)\)/);
        console.log("Chromium verified managed notification placement, inline action clicks, focus retention, idle expiry and resize");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyAutomaticTooltip() {
    const {chromium} = require("playwright");
    const host = spawn(path.resolve(process.argv[2]), ["--tooltips"], {stdio: ["ignore", "pipe", "pipe"]});
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    let browser;
    try {
        const [url] = await once(output, "line");
        const args = process.argv[4] === "--chromium-single-process" ? ["--single-process"] : [];
        browser = await chromium.launch({args});
        const page = await browser.newPage({viewport: {width: 320, height: 128}});
        await page.addInitScript(() => {
            window.termiteFrames = [];
            document.addEventListener("termite:frame", (event) => {
                if (event.detail.frame) window.lastTermiteFrame = event.detail.frame;
                if (event.detail.routed) window.termiteFrames.push(event.detail.routed);
            }, true);
        });
        await page.goto(url);
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 40);
        const rowText = (row) => page.evaluate((row) => {
            const frame = window.lastTermiteFrame;
            return frame.cells.slice(row * frame.columns, (row + 1) * frame.columns)
                .map((cell) => cell.symbol).join("");
        }, row);
        const waitForRow = (row, text, mode, options) => page.waitForFunction(([row, text, mode]) => {
            const frame = window.lastTermiteFrame;
            const value = frame.cells.slice(row * frame.columns, (row + 1) * frame.columns)
                .map((cell) => cell.symbol).join("");
            return mode === "equal" ? value === text : mode === "prefix" ? value.startsWith(text) : value.includes(text);
        }, [row, text, mode], options);
        // Hovering the label shows its styled content after the dwell, below the pointer.
        await page.mouse.move(12, 8);
        await waitForRow(1, "A Styled hint over the button ", "prefix");
        const surface = await page.evaluate(() => [41, 42].map((index) => window.lastTermiteFrame.cells[index]));
        assert.deepEqual(surface.map((cell) => [cell.symbol, cell.background, cell.foreground, cell.bold]),
            [[" ", "#102030", "#e0e0ff", false], ["S", "#102030", "#e0e0ff", true]]);
        assert.deepEqual(await page.locator("#screen span").evaluateAll((cells) => {
            const cell = cells.find((element) => element.textContent === "S");
            const style = getComputedStyle(cell);
            return [cell.style.left, cell.style.top, style.backgroundColor, style.fontWeight];
        }), ["16px", "16px", "rgb(16, 32, 48)", "700"]);
        // The surface is input-transparent: a move onto it targets the button beneath.
        let start = await page.evaluate(() => window.termiteFrames.length);
        await page.mouse.move(20, 24);
        await page.waitForFunction((start) => window.termiteFrames.slice(start).some((frame) =>
            frame.input.kind === "pointer" && frame.input.pointer === "move" && frame.target === 3), start);
        await waitForRow(1, "Action ", "prefix");
        await page.mouse.click(20, 24);
        await page.waitForFunction(() => window.termiteFrames.some((frame) =>
            frame.input.pointer?.up === "left" && frame.target === 3 && frame.outcome.action === 42));
        // A visible tooltip follows a narrower viewport and leaves when the pointer exits.
        await page.mouse.move(12, 8);
        await waitForRow(1, "Styled hint", "includes");
        await page.setViewportSize({width: 160, height: 128});
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 20);
        await waitForRow(1, "A Styled hint over  ", "equal");
        assert.equal(await rowText(2), "  the button        ");
        await page.locator("#screen").dispatchEvent("pointerleave", {pointerId: 1, clientX: 12, clientY: 8});
        await waitForRow(1, "Action ", "prefix", {timeout: 2000});
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /Action\(42\)/);
        console.log("Chromium automatic tooltip dwell, styled paint, pointer transparency, resize and exit verified");
    } finally {
        if (browser) await browser.close();
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyClipboard(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--clipboard"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        const origin = new URL(url).origin;
        await page.context().grantPermissions(["clipboard-read", "clipboard-write"], {origin});
        await page.setViewportSize({width: 192, height: 128});
        await page.goto(url);
        await page.evaluate(() => {
            window.termiteClipboard = [];
            document.addEventListener("termite:clipboard", (event) => {
                window.termiteClipboard.push(event.detail);
            }, true);
        });
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 24);
        await page.evaluate(() => navigator.clipboard.writeText("before"));
        // The connect resize is not a gesture: the session keeps the copy and the page is untouched.
        assert.match(trace, /Effect\(Resized\(Size \{ columns: 24, rows: 8 \}\), Unavailable\(Gesture\), clipboard=Some\("resized"\)\)/);
        const copied = "Grüße 界\n\u0007";
        await page.keyboard.press("F7");
        await page.waitForFunction(() => window.termiteClipboard.length === 1);
        assert.deepEqual(await page.evaluate(() => window.termiteClipboard), [{text: copied, written: true}]);
        assert.equal(await page.evaluate(() => navigator.clipboard.readText()), copied);
        // A pointer click on the copy button is also a gesture.
        await page.evaluate(() => navigator.clipboard.writeText("before"));
        await page.mouse.click(2 * 8 + 4, 1 * 16 + 8);
        await page.waitForFunction(() => window.termiteClipboard.length === 2);
        assert.equal(await page.evaluate(() => navigator.clipboard.readText()), copied);
        // The browser client has no bell, and disabled export keeps the copy local.
        await page.keyboard.press("F8");
        await page.keyboard.press("F9");
        const deadline = Date.now() + 5000;
        while (!/clipboard=Some\("local"\)\)\n/.test(trace) && Date.now() < deadline) {
            await new Promise((resolve) => setTimeout(resolve, 20));
        }
        assert.match(trace, /Effect\(Action\(75\), Unavailable\(Unsupported\), clipboard=Some\("Grüße 界\\n\\u\{7\}"\)\)/);
        assert.match(trace, /Effect\(Action\(76\), Unavailable\(Disabled\), clipboard=Some\("local"\)\)/);
        assert.equal(await page.evaluate(() => window.termiteClipboard.length), 2);
        assert.equal(await page.evaluate(() => navigator.clipboard.readText()), copied);
        assert.equal((trace.match(/Emitted/g) || []).length, 2);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified gesture-gated clipboard export, Unicode payload, local fallback and unsupported bell");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyScreenSelection(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--screen-selection"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        const origin = new URL(url).origin;
        await page.context().grantPermissions(["clipboard-read", "clipboard-write"], {origin});
        await page.setViewportSize({width: 128, height: 96});
        await page.goto(url);
        await page.evaluate(() => {
            window.termiteClipboard = [];
            document.addEventListener("termite:clipboard", (event) => {
                window.termiteClipboard.push(event.detail);
            }, true);
        });
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 16
            && window.lastTermiteFrame.cells[0].symbol === "h");
        const at = (column, row) => [column * 8 + 4, row * 16 + 8];
        const selections = () => [...trace.matchAll(/Selection\((None|Some\("((?:[^"\\]|\\.)*)"\)), outcome=/g)]
            .map((match) => match[2] === undefined ? null : JSON.parse(`"${match[2]}"`));
        const lastSelection = async (expected) => {
            const deadline = Date.now() + 5000;
            while (selections().at(-1) !== expected && Date.now() < deadline) {
                await new Promise((resolve) => setTimeout(resolve, 20));
            }
            assert.equal(selections().at(-1), expected, trace);
        };
        const selected = (column, row) => page.evaluate(([column, row]) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[row * columns + column].background === "#000080";
        }, [column, row]);
        // A drag from column 6 of the first label to column 5 of the second skips "plain".
        await page.mouse.move(...at(6, 0));
        await page.mouse.down();
        await page.mouse.move(...at(5, 2));
        await page.mouse.up();
        await page.waitForFunction(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[2 * columns + 4].background === "#000080";
        });
        await lastSelection("world\nsecon");
        assert.deepEqual(await Promise.all([[5, 0], [6, 0], [0, 1], [4, 2], [5, 2]]
            .map(([column, row]) => selected(column, row))), [false, true, false, true, false]);
        // A real Ctrl+C copies through the browser clipboard during the key gesture.
        await page.evaluate(() => navigator.clipboard.writeText("before"));
        await page.keyboard.press("Control+c");
        await page.waitForFunction(() => window.termiteClipboard.length === 1);
        assert.deepEqual(await page.evaluate(() => window.termiteClipboard), [{text: "world\nsecon", written: true}]);
        assert.equal(await page.evaluate(() => navigator.clipboard.readText()), "world\nsecon");
        // A double click selects the whole label and a triple click its container.
        await page.mouse.move(...at(2, 0));
        for (let index = 0; index < 2; index++) {
            await page.mouse.down();
            await page.mouse.up();
        }
        await lastSelection("hello world");
        await page.waitForFunction(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[10].background === "#000080" && cells[2 * columns].background !== "#000080";
        });
        await page.mouse.down();
        await page.mouse.up();
        await lastSelection("hello world\nsecond line");
        await page.waitForFunction(() => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells[2 * columns + 10].background === "#000080";
        });
        assert.deepEqual(await Promise.all([[0, 1], [0, 3]].map(([column, row]) => selected(column, row))),
            [false, false]);
        await page.keyboard.press("Control+c");
        await page.waitForFunction(() => window.termiteClipboard.length === 2);
        assert.equal(await page.evaluate(() => navigator.clipboard.readText()), "hello world\nsecond line");
        // A later single click clears the selection, and Ctrl+C then interrupts without copying.
        await new Promise((resolve) => setTimeout(resolve, 600));
        await page.mouse.click(...at(2, 0));
        await lastSelection(null);
        await page.waitForFunction(() => window.lastTermiteFrame.cells[0].background !== "#000080");
        await page.keyboard.press("Control+c");
        // The trace arrives in chunks, so wait for the whole line, not just its start.
        const quitLine = /Selection\(None, outcome=Quit, clipboard=Some\("hello world\\nsecond line"\)\)\n/;
        const deadline = Date.now() + 5000;
        while (!quitLine.test(trace) && Date.now() < deadline) {
            await new Promise((resolve) => setTimeout(resolve, 20));
        }
        assert.match(trace, quitLine);
        assert.equal(await page.evaluate(() => window.termiteClipboard.length), 2);
        await page.goto("about:blank");
        await boundedExit(exited);
        console.log("Chromium verified screen text selection by drag, double and triple click, and Ctrl+C clipboard copy");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyHeaderClock(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--header-clock"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 320, height: 64});
        await page.goto(url);
        // A 40-column header reserves columns 30-39 and centers the time in 31-38.
        const clockAt = (row) => page.evaluate((row) => {
            const {cells, columns} = window.lastTermiteFrame;
            return cells.slice(row * columns + 30, row * columns + 40).map((cell) => cell.symbol).join("");
        }, row);
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 40);
        const first = await clockAt(0);
        assert.match(first, /^ \d\d:\d\d:\d\d $/);
        const local = (date) => [date.getHours(), date.getMinutes(), date.getSeconds()]
            .map((part) => String(part).padStart(2, "0")).join(":");
        const seconds = (text) => text.trim().split(":").reduce((total, part) => total * 60 + Number(part), 0);
        const drift = Math.abs(seconds(first) - seconds(local(new Date())));
        assert.ok(Math.min(drift, 86400 - drift) <= 2, `${first} versus host ${local(new Date())}`);
        assert.equal(await page.evaluate(() =>
            window.lastTermiteFrame.cells.slice(0, 11).map((cell) => cell.symbol).join("")), "Menu Clock ");
        // Without input, the page heartbeat brings the next second into the slot.
        const inputs = await page.evaluate(() => window.termiteFrames.length);
        await page.waitForFunction((first) => {
            const {cells} = window.lastTermiteFrame;
            const text = cells.slice(30, 40).map((cell) => cell.symbol).join("");
            return /^ \d\d:\d\d:\d\d $/.test(text) && text !== first;
        }, first, {timeout: 3000});
        // Name any other input that reached the host, so a failure shows what arrived.
        const unexpected = await page.evaluate((inputs) => window.termiteFrames.slice(inputs)
            .filter((event) => !(event.input.kind === "pointer" && event.input.pointer === "move"))
            // Chromium can report the page gaining focus at any time; that is not user input.
            .filter((event) => event.input.kind !== "terminal_focus")
            .map((event) => JSON.stringify(event.input)), inputs);
        assert.deepEqual(unexpected, [], `input other than the heartbeat reached the host: ${unexpected.join(", ")}`);
        // The clock cells expand the header like the rest of it and dispatch no action.
        await page.mouse.click(35 * 8 + 4, 8);
        await page.waitForFunction(() => {
            const {cells, columns} = window.lastTermiteFrame;
            const row = (index) => cells.slice(index * columns, (index + 1) * columns).map((cell) => cell.symbol).join("");
            return row(0).trim() === "" && row(1).startsWith("Menu Clock") && /^ \d\d:\d\d:\d\d $/.test(row(1).slice(30));
        });
        assert.doesNotMatch(trace, /Action\(71\)/);
        await page.mouse.click(1 * 8 + 4, 1 * 16 + 8);
        await page.waitForFunction(() => window.termiteFrames.some((event) => event.outcome.action === 71));
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified the host-time header clock, heartbeat refresh without input, slot geometry and expansion");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyComponentNotifications(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--component-notifications"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    const notifications = () => [...trace.matchAll(/ComponentNotification\((.*)\)\n/g)]
        .map(([, json]) => JSON.parse(json))
        .map(({kind, component, size, virtual_size}) =>
            [kind, component.key, size && `${size.columns}x${size.rows}`,
                virtual_size && `${virtual_size.columns}x${virtual_size.rows}`].filter(Boolean).join(" "));
    const reported = async (expected) => {
        const deadline = Date.now() + 5000;
        while (notifications().length < expected.length && Date.now() < deadline) {
            await new Promise((resolve) => setTimeout(resolve, 20));
        }
        assert.deepEqual(notifications(), expected);
    };
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 64});
        await page.goto(url);
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 24);
        // A routed input reports the initial frame, then a narrower viewport resizes both.
        await page.mouse.move(150, 56);
        const initial = ["show 2", "resize 2 12x1 12x1", "show 3", "resize 3 24x1 24x1"];
        await reported(initial);
        await page.setViewportSize({width: 160, height: 64});
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 20);
        const narrowed = ["resize 2 10x1 10x1", "resize 3 20x1 20x1"];
        await reported([...initial, ...narrowed]);
        // A real drag on the field captures the pointer until the button is released.
        await page.mouse.move(2 * 8 + 4, 24);
        await page.mouse.down();
        await page.mouse.move(6 * 8 + 4, 24);
        await reported([...initial, ...narrowed, "capture 3"]);
        await page.mouse.up();
        await reported([...initial, ...narrowed, "capture 3", "release 3"]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified component show, resize, capture and release notifications from viewport resizes and a real drag");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyCommandFuzzy(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--command-fuzzy"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 192, height: 96});
        await page.goto(url);
        // Each expected row lists its label and the columns painted in bold.
        const rows = (expected) => page.waitForFunction((expected) => {
            const frame = window.lastTermiteFrame;
            if (frame?.columns !== 24 || frame.rows !== 6) return false;
            return expected.every(([label, bold], index) => {
                const cells = frame.cells.slice((index + 1) * 24, (index + 2) * 24);
                const text = cells.map((cell) => cell.symbol || " ").join("").trimEnd();
                return text === label && cells.every((cell, column) =>
                    column >= label.length || Boolean(cell.bold) === bold.includes(column));
            });
        }, expected);
        await page.waitForFunction(() => window.lastTermiteFrame?.columns === 24);
        await page.keyboard.type("qt");
        await rows([["Quit", [0, 3]], ["Toggle quiet mode", [7, 11]], ["Quick start", [0, 7]], ["", []]]);
        await page.keyboard.press("Backspace");
        await page.keyboard.press("Backspace");
        await page.keyboard.type("sc");
        await rows([["Screenshot", [0, 1]], ["", []]]);
        await page.keyboard.press("Backspace");
        await page.keyboard.press("Backspace");
        await page.keyboard.type("tq");
        await rows([["Toggle quiet mode", [0, 7]], ["", []]]);
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        assert.match(trace, /Ranked\("qt", quit\[0, 3\] quiet\[7, 11\] start\[0, 7\]\)/);
        assert.match(trace, /Ranked\("", shot\[\] quit\[\] quiet\[\] start\[\] theme\[\]\)/);
        console.log("Chromium verified fuzzy command ranking, exclusion and matched offsets from typed queries");
    } finally {
        output.close();
        if (host.exitCode === null) host.kill();
    }
}

async function verifyAccessibilityMirror(page) {
    const host = spawn(path.resolve(process.argv[2]), ["--accessibility"], {
        stdio: ["ignore", "pipe", "pipe"],
    });
    const exited = once(host, "exit");
    let trace = "";
    host.stderr.on("data", (chunk) => { trace += chunk; });
    // Wait for a trace line, running `nudge` while waiting when given.
    const traced = async (pattern, nudge = async () => {}) => {
        const deadline = Date.now() + 10_000;
        while (!pattern.test(trace) && Date.now() < deadline) {
            await nudge();
            await new Promise((resolve) => setTimeout(resolve, 25)); // allow-sleep: poll interval inside a 10 s trace deadline
        }
        assert.match(trace, pattern);
    };
    const output = createInterface({input: host.stdout});
    try {
        const [url] = await once(output, "line");
        await page.setViewportSize({width: 384, height: 224});
        await page.goto(url);
        const screen = page.locator("#screen");
        const action = (key, kind) => screen.evaluate((element, detail) => element.dispatchEvent(
            new CustomEvent("termite:accessibility-action", {detail})), {key, action: kind});
        // Roles and names come from the semantic tree, not from the cells.
        const application = page.getByRole("application", {name: "Settings"});
        await application.waitFor();
        assert.equal(await application.getAttribute("id"), "screen");
        assert.equal(await page.locator("#screen > .cells").getAttribute("aria-hidden"), "true");
        const checkbox = page.getByRole("checkbox", {name: "Reduce motion"});
        assert.equal(await checkbox.getAttribute("aria-checked"), "false");
        assert.equal(await page.getByRole("tab", {selected: true}).getAttribute("aria-label"), "General");
        assert.equal(await page.getByRole("tab").count(), 2);
        const combobox = page.getByRole("combobox", {name: "Theme"});
        assert.equal(await combobox.getAttribute("aria-expanded"), "false");
        const save = page.getByRole("button", {name: "Save"});
        assert.equal(await save.count(), 1);
        // Mirror elements lie over their widget's cells and let the pointer through.
        const placement = await save.evaluate((element) => {
            const style = getComputedStyle(element);
            return [style.pointerEvents, style.color, element.getBoundingClientRect().height];
        });
        assert.deepEqual(placement, ["none", "rgba(0, 0, 0, 0)", 16]);
        // The mirror paints nothing: the page looks the same without it.
        const withMirror = await page.screenshot();
        await page.evaluate(() => { document.querySelector("#screen .a11y").style.display = "none"; });
        const withoutMirror = await page.screenshot();
        await page.evaluate(() => { document.querySelector("#screen .a11y").style.display = ""; });
        assert.ok(withMirror.equals(withoutMirror), "the mirror changed the painted page");
        const snapshot = await screen.ariaSnapshot();
        for (const line of [
            '- application "Settings"', '- banner "Settings"', '- tablist', '- tab "General" [selected]',
            '- checkbox "Reduce motion"', '- combobox "Theme"', '- button "Save"', "Unsaved changes",
        ]) {
            assert.ok(snapshot.includes(line), `${line} missing from\n${snapshot}`);
        }
        // Chromium's computed tree has no painted cell text: no separator rule,
        // no single-cell glyph runs.
        const cdp = await page.context().newCDPSession(page);
        const {nodes} = await cdp.send("Accessibility.getFullAXTree");
        const shown = nodes.filter((node) => !node.ignored);
        const named = (role, name) => shown.some((node) => node.role?.value === role && node.name?.value === name);
        assert.ok(named("application", "Settings"), "the screen is an application");
        assert.ok(named("checkbox", "Reduce motion"), "the checkbox is in Chromium's tree");
        assert.ok(named("button", "Save"), "the button is in Chromium's tree");
        const texts = shown.map((node) => node.name?.value ?? "").filter(Boolean);
        assert.ok(!texts.some((text) => /[─━│┃╭╮╰╯]/.test(text)), texts.join("|"));
        const glyphs = shown.filter((node) => node.role?.value === "StaticText" && [...(node.name?.value ?? "")].length === 1);
        assert.deepEqual(glyphs.map((node) => node.name.value), []);
        await cdp.detach();
        // Focus moves with Tab, and #screen points at the focused node.
        const active = () => screen.getAttribute("aria-activedescendant");
        assert.equal(await active(), "a11y-11");
        assert.equal(await screen.evaluate((element) => document.activeElement === element), true);
        await page.keyboard.press("Tab");
        await page.waitForFunction(() => document.querySelector("#screen").getAttribute("aria-activedescendant") === "a11y-12");
        assert.equal(await page.locator("#a11y-12").getAttribute("role"), "combobox");
        // Expand the select through an accessibility action.
        await action("12", "expand");
        await page.waitForFunction(() => document.querySelector("#a11y-12").getAttribute("aria-expanded") === "true");
        await action("12", "collapse");
        await page.waitForFunction(() => document.querySelector("#a11y-12").getAttribute("aria-expanded") === "false");
        // A reader's press on the button saves; the notification reaches the polite region.
        await save.dispatchEvent("click");
        await traced(/Action\(90\)/);
        const polite = page.locator('.a11y-live[aria-live="polite"]');
        await page.waitForFunction(() => document.querySelector('.a11y-live[aria-live="polite"]').textContent
            === "Information: Saved. Settings stored");
        assert.equal(await polite.getAttribute("role"), "status");
        assert.equal(await page.getByRole("status").filter({hasText: "Settings stored"}).count(), 1);
        // Checking the box by action switches reduced motion: the painter stops
        // the blink although the system asks for none, and the element is kept.
        const blink = page.locator("#screen .blink-slow").first();
        assert.equal(await blink.evaluate((element) => getComputedStyle(element).animationName), "text-blink");
        await checkbox.evaluate((element) => { window.mirrorCheckbox = element; });
        await action("11", "activate");
        await traced(/ReducedMotion\(true\)/);
        await page.waitForFunction(() => document.querySelector("#a11y-11").getAttribute("aria-checked") === "true");
        await page.waitForFunction(() => document.querySelector("#screen").classList.contains("reduced-motion"));
        assert.equal(await blink.evaluate((element) => getComputedStyle(element).animationName), "none");
        assert.equal(await checkbox.evaluate((element) => element === window.mirrorCheckbox), true);
        await checkbox.dispatchEvent("click");
        await traced(/ReducedMotion\(false\)/);
        await page.waitForFunction(() => !document.querySelector("#screen").classList.contains("reduced-motion"));
        assert.equal(await blink.evaluate((element) => getComputedStyle(element).animationName), "text-blink");
        // A press on a tab selects it.
        await page.getByRole("tab", {name: "About"}).dispatchEvent("click");
        await page.waitForFunction(() => document.querySelector('[role="tab"][aria-selected="true"]')?.getAttribute("aria-label") === "About");
        assert.ok((await screen.ariaSnapshot()).includes("Termite settings demo"));
        // Media-query changes reach the session.
        await page.emulateMedia({reducedMotion: "reduce", forcedColors: "active"});
        await page.waitForFunction(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
        await screen.focus();
        // The application reads the preferences on its next input.
        await traced(/Preferences\(reduced_motion=true, contrast=NoPreference, forced_colors=true\)/,
            () => page.keyboard.press("x"));
        await page.emulateMedia({reducedMotion: "no-preference", forcedColors: "none"});
        await page.goto("about:blank");
        assert.deepEqual(await boundedExit(exited), [0, null]);
        console.log("Chromium verified the accessibility mirror: roles, names and states by role, the AX tree without cell glyphs, aria-activedescendant after Tab, live regions, accessibility actions, blink following the session and preference reports");
    } finally {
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
        const connect = {kind: "connect", input: {mouse: true}, columns: 7, rows: 5};
        assert.equal((await post(1, connect, "http://localhost")).status, 403);
        const connected = await post(1, connect);
        assert.equal(connected.status, 200);
        const connectedPayload = await connected.json();
        assert.equal(connectedPayload.pointer, null);
        assert.deepEqual(connectedPayload.frame.cells[0].attributes, {
            dim: false, italic: true, overline: true, reverse: false, hidden: false, strike: false,
            underline: "double", underline_color: "#00ffff", blink: "none",
        });
        for (const [row, expected] of [[1, "text"], [2, "pointer"], [0, "pointer"], [4, null]]) {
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

async function verifyImagesOnly() {
    // node tests/verify_browser.cjs BROWSER REPLAY --chromium-single-process --images-only
    const {chromium} = require("playwright");
    const args = process.argv[4] === "--chromium-single-process" ? ["--single-process"] : [];
    const browser = await chromium.launch({args});
    try {
        const page = await browser.newPage({viewport: {width: 640, height: 256}});
        await page.addInitScript(() => {
            document.addEventListener("termite:frame", (event) => {
                if (event.detail.frame) window.lastTermiteFrame = event.detail.frame;
            }, true);
        });
        await verifyImages(page);
    } finally {
        await browser.close();
    }
}

async function verifyChartInteractionOnly() {
    // node tests/verify_browser.cjs BROWSER REPLAY --chromium-single-process --chart-interaction-only
    const {chromium} = require("playwright");
    const args = process.argv[4] === "--chromium-single-process" ? ["--single-process"] : [];
    const browser = await chromium.launch({args});
    try {
        const page = await browser.newPage();
        await page.addInitScript(() => {
            document.addEventListener("termite:frame", (event) => {
                if (event.detail.frame) window.lastTermiteFrame = event.detail.frame;
            }, true);
        });
        await verifyChartInteraction(page);
    } finally {
        await browser.close();
    }
}

async function verifyAccessibilityOnly() {
    // node tests/verify_browser.cjs BROWSER REPLAY --chromium-single-process --accessibility-only
    const {chromium} = require("playwright");
    const args = process.argv[4] === "--chromium-single-process" ? ["--single-process"] : [];
    const browser = await chromium.launch({args});
    try {
        await verifyAccessibilityMirror(await browser.newPage({reducedMotion: "no-preference"}));
    } finally {
        await browser.close();
    }
}

const checks = process.argv.includes("--accessibility-only")
    ? verifyAccessibilityOnly()
    : process.argv.includes("--images-only")
    ? verifyImagesOnly()
    : process.argv.includes("--chart-interaction-only")
    ? verifyChartInteractionOnly()
    : process.argv[3] === "--host-only"
    ? verifyProtocolClose()
    : verify().then(verifyAutomaticTooltip).then(verifyProtocolClose);
checks.catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
