"use strict";

// Run a Termite example app inside this page as WebAssembly, with no server.
//
// termite_web.wasm (crates/termite-web) holds headless sessions that answer the
// browser transport's JSON packets in-process. This script loads it, opens the
// demo named by ?app=, installs window.termiteTransport and then loads app.js,
// the same page painter BrowserHost serves, which sends input packets and
// paints the frames that come back. Its 120 ms heartbeat advances the clock.

(async () => {
    const status = document.querySelector("#status");
    const app = new URLSearchParams(location.search).get("app") || "calculator";
    const fail = (message) => {
        document.documentElement.dataset.termite = "unavailable";
        status.hidden = false;
        status.textContent = message;
    };

    let exports;
    try {
        const response = await fetch("termite_web.wasm");
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        ({instance: {exports}} = await WebAssembly.instantiate(await response.arrayBuffer(), {}));
    } catch {
        fail("This build of the site has no WebAssembly demos. Run “just wasm”, then “just site-serve”.");
        return;
    }

    const encoder = new TextEncoder();
    const decoder = new TextDecoder();
    // Copy text into the module's input buffer; returns its length in bytes.
    const put = (text) => {
        const bytes = encoder.encode(text);
        const pointer = exports.termite_web_buffer(bytes.length);
        new Uint8Array(exports.memory.buffer, pointer, bytes.length).set(bytes);
        return bytes.length;
    };
    const reply = () => decoder.decode(new Uint8Array(
        exports.memory.buffer, exports.termite_web_reply(), exports.termite_web_reply_length()));

    const offset = -new Date().getTimezoneOffset() * 60;
    const handle = exports.termite_web_open(put(app), Date.now() / 1000, offset);
    if (!handle) {
        fail(`There is no demo called "${app}".`);
        return;
    }
    let open = true;
    window.termiteTransport = {
        unavailable: null,
        autofocus: false,
        async send(message) {
            // Answer in a later task, as a network reply would: a reply within the
            // same task repaints between pointerdown and mousedown, and Chromium
            // then moves focus away from the detached cell that was clicked.
            await new Promise((resolve) => setTimeout(resolve, 0));
            if (!open) throw new Error("The demo has ended.");
            let code;
            try {
                code = exports.termite_web_send(handle, put(JSON.stringify({version: 1, message})), performance.now());
            } catch (error) {
                open = false;
                throw new Error(`The demo stopped: ${error.message}`);
            }
            const body = reply();
            if (code !== 200) throw new Error(`Session request failed (${code}): ${body}`);
            return JSON.parse(body);
        },
        disconnect() {
            if (open) exports.termite_web_close(handle);
            open = false;
        },
    };
    document.documentElement.dataset.termite = "running";
    const painter = document.createElement("script");
    painter.src = "app.js";
    document.head.append(painter);
})();
