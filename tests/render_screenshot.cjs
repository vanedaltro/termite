// Render a Termite SVG frame export to a PNG the way docs/screenshots are made.
//
// Usage: node tests/render_screenshot.cjs IN.svg OUT.png
//
// Needs Playwright with Chromium on NODE_PATH. The page is the SVG's own size
// at device scale factor 2, so a 94 x 24 cell frame (752 x 384) becomes a
// 1504 x 768 PNG.
const { chromium } = require("playwright");
const fs = require("fs");

(async () => {
    const [svgPath, pngPath] = process.argv.slice(2);
    if (!svgPath || !pngPath) {
        console.error("usage: node tests/render_screenshot.cjs IN.svg OUT.png");
        process.exit(2);
    }
    const svg = fs.readFileSync(svgPath, "utf8");
    const size = svg.match(/width="(\d+)" height="(\d+)"/);
    if (!size) throw new Error(`${svgPath} has no width and height`);
    const [width, height] = [Number(size[1]), Number(size[2])];
    const browser = await chromium.launch({ args: ["--single-process"] });
    try {
        const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2 });
        await page.setContent(`<html><body style="margin:0;background:#000">${svg}</body></html>`);
        await page.screenshot({ path: pngPath, clip: { x: 0, y: 0, width, height } });
    } finally {
        await browser.close();
    }
})();
