"use strict";

// Drive the website's search in Chromium, with the keyboard only.
//
// Usage: node tests/verify_site_search.cjs SITE_DIR [--chromium-single-process]
//
// SITE_DIR is `python3 site/build.py --out SITE_DIR` output. The check serves
// it over HTTP and, on a guide page, presses "/" to reach the header search
// box, types a C symbol, moves through the results with the arrow keys and
// opens one with Enter. It checks the combobox and listbox markup
// (aria-expanded, aria-activedescendant, aria-selected), that Escape closes
// the list, that Enter with no result chosen opens the search page, and that
// the search page lists results for ?q= with a language filter. It also opens
// a generated reference page from file:// to check that search works without
// a server. Needs Playwright with Chromium on NODE_PATH.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");
const { pathToFileURL } = require("node:url");

const TYPES = {
    ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8", ".png": "image/png", ".svg": "image/svg+xml",
    ".json": "application/json", ".wasm": "application/wasm",
};

function serve(root) {
    const server = http.createServer((request, response) => {
        const url = new URL(request.url, "http://localhost");
        let file = path.join(root, decodeURIComponent(url.pathname));
        if (!file.startsWith(root)) file = root;
        if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, "index.html");
        fs.readFile(file, (error, data) => {
            if (error) {
                response.writeHead(404, { "Content-Type": "text/plain" });
                response.end("not found");
                return;
            }
            response.writeHead(200, { "Content-Type": TYPES[path.extname(file)] || "application/octet-stream" });
            response.end(data);
        });
    });
    return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

async function headerSearch(page, base) {
    await page.goto(`${base}/guides/install.html`);
    const input = page.locator("#site-search-input");
    assert.equal(await page.locator('form.site-search[role="search"]').count(), 1, "the header has a search landmark");
    assert.equal(await input.getAttribute("role"), "combobox");
    assert.equal(await input.getAttribute("aria-controls"), "site-search-results");
    assert.equal(await input.getAttribute("aria-expanded"), "false");

    // "/" moves focus to the search box from anywhere on the page.
    await page.locator("main").click({ position: { x: 5, y: 5 } });
    await page.keyboard.press("/");
    await page.waitForFunction(() => document.activeElement && document.activeElement.id === "site-search-input");

    await page.keyboard.type("termite_open");
    await page.waitForSelector('#site-search-results:not([hidden]) [role="option"]');
    assert.equal(await input.getAttribute("aria-expanded"), "true");
    const first = page.locator('#site-search-results [role="option"]').first();
    assert.match(await first.innerText(), /termite_open/);
    await page.waitForFunction(() => /\d+ results?/.test(document.getElementById("site-search-status").textContent));

    // Arrow keys move the active option; focus stays in the box.
    await page.keyboard.press("ArrowDown");
    const active = await input.getAttribute("aria-activedescendant");
    assert.ok(active, "ArrowDown chooses an option");
    assert.equal(await page.locator(`#${active}`).getAttribute("aria-selected"), "true");
    await page.keyboard.press("ArrowDown");
    const second = await input.getAttribute("aria-activedescendant");
    assert.notEqual(second, active, "ArrowDown moves to the next option");
    await page.keyboard.press("ArrowUp");
    assert.equal(await input.getAttribute("aria-activedescendant"), active, "ArrowUp moves back");
    assert.equal(await page.evaluate(() => document.activeElement.id), "site-search-input");

    // Escape closes the list and keeps the query.
    await page.keyboard.press("Escape");
    assert.equal(await input.getAttribute("aria-expanded"), "false");
    assert.equal(await page.locator("#site-search-results").isHidden(), true);
    assert.equal(await input.inputValue(), "termite_open");

    // Enter opens the chosen result.
    await page.keyboard.press("ArrowDown");
    await page.waitForSelector('#site-search-results:not([hidden]) [role="option"]');
    await page.keyboard.press("ArrowDown");
    const href = await page.locator(`#${await input.getAttribute("aria-activedescendant")}`).getAttribute("data-href");
    const chosen = new URL(href, page.url()).href;
    await Promise.all([page.waitForURL((url) => url.href === chosen), page.keyboard.press("Enter")]);
    assert.match(page.url(), /\/api\/c\/termite-h\.html#termite_open$/);
    assert.equal(await page.locator("#termite_open").count(), 1, "the result's anchor exists");

    // Enter with no option chosen opens the search page with the query.
    await page.keyboard.press("/");
    await page.keyboard.type("RunTest");
    await page.waitForSelector('#site-search-results:not([hidden]) [role="option"]');
    await Promise.all([page.waitForURL(/\/search\.html\?q=RunTest$/), page.keyboard.press("Enter")]);
}

async function searchPage(page, base) {
    await page.goto(`${base}/search.html?q=${encodeURIComponent("go: RunTest")}`);
    assert.equal(await page.locator("#search-page-input").inputValue(), "go: RunTest");
    await page.waitForSelector("#search-page-results li");
    const links = await page.locator("#search-page-results li > a").evaluateAll(
        (anchors) => anchors.map((anchor) => anchor.getAttribute("href")));
    assert.ok(links.length > 0, "the search page lists results");
    assert.ok(links.every((href) => href.startsWith("api/go/")), `the go: filter keeps Go results: ${links}`);
    assert.equal(links[0], "api/go/tui-tuitest.html#RunTest", "an exact name ranks first");
    assert.match(await page.locator("#search-page-status").innerText(), /results? for/);

    // Typing a new query updates the list; a Python symbol is found too.
    await page.locator("#search-page-input").fill("python: Session.poll");
    await page.waitForFunction(() => {
        const first = document.querySelector("#search-page-results li > a");
        return first && first.getAttribute("href") === "api/python/termite_tui.html#Session.poll";
    });
    await page.locator("#search-page-input").fill("zzzz-no-such-name");
    await page.waitForFunction(() => /No results/.test(document.getElementById("search-page-status").textContent));
}

async function fromFile(page, root) {
    // The index is a script, not a fetch, so search also works from file:// URLs.
    await page.goto(pathToFileURL(path.join(root, "api", "cpp", "termite-hpp.html")).href);
    await page.locator("#site-search-input").focus();
    await page.keyboard.type("Session::poll");
    await page.waitForSelector('#site-search-results:not([hidden]) [role="option"]');
    const first = page.locator('#site-search-results [role="option"]').first();
    assert.match(await first.innerText(), /Session::poll/);
}

async function main() {
    const args = process.argv.slice(2);
    const single = args.includes("--chromium-single-process");
    const positional = args.filter((arg) => !arg.startsWith("--"));
    if (positional.length !== 1) {
        console.error("usage: node tests/verify_site_search.cjs SITE_DIR [--chromium-single-process]");
        process.exit(2);
    }
    const root = path.resolve(positional[0]);
    assert.ok(fs.existsSync(path.join(root, "search-index.js")), `${root} has no search-index.js`);
    const { chromium } = require("playwright");
    const server = await serve(root);
    const base = `http://127.0.0.1:${server.address().port}`;
    const browser = await chromium.launch({ args: single ? ["--single-process"] : [] });
    try {
        const page = await browser.newPage();
        const errors = [];
        page.on("pageerror", (error) => errors.push(error.message));
        await headerSearch(page, base);
        await searchPage(page, base);
        await fromFile(page, root);
        assert.deepEqual(errors, [], "no script errors");
    } finally {
        await browser.close();
        server.close();
    }
    console.log("site search check passed");
}

main().catch((error) => {
    console.error(error);
    process.exit(1);
});
