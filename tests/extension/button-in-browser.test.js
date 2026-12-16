// The page's button in a real browser (headless Edge, a scratch profile): a page that hides the custom elements it
// never defines, as Reddit does, hid the button's host, so the button was invisible and couldn't be tapped (bugs.md,
// 2026-12-03). The Node harness draws nothing, so only a browser shows this. Its native host is a stand-in in the
// scratch profile, so nothing reaches an installed app; nothing is clicked. Runs where Edge is installed, not on
// GitHub's runners. HDM_EXTENSION_DIR tries another copy of the extension.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { spawn } = require("node:child_process");

const EDGE = "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge";
const root = path.join(__dirname, "..", "..");
const extension = process.env.HDM_EXTENSION_DIR || path.join(root, "extension");
const skip = process.env.CI ? "GitHub's runners" : process.platform !== "darwin" || !fs.existsSync(EDGE) ? "no Edge here" : false;
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

const PAGE = `<!doctype html><meta charset="utf-8"><title>TEST hidden custom elements</title>
<style>:not(:defined) { visibility: hidden; } body { margin: 0; }</style>
<video src="/clip.mp4" width="640" height="360" muted controls style="display:block;margin:40px;background:#333"></video>`;

// A promise that fails after `ms`, so that a browser that stopped answering fails the test and lets it clean up.
function within(what, promise, ms = 10000) {
    let timer;
    return Promise.race([promise, new Promise((_, fail) => { timer = setTimeout(() => fail(new Error(`no answer from ${what}`)), ms); })])
        .finally(() => clearTimeout(timer));
}

async function until(what, read, ms = 20000) {
    for (const end = Date.now() + ms; ; await sleep(200)) {
        const value = await within(what, Promise.resolve().then(read)).catch(() => null);
        if (value) return value;
        assert.ok(Date.now() < end, `waited too long for ${what}`);
    }
}

function profile(dir) {
    const key = JSON.parse(fs.readFileSync(path.join(extension, "manifest.json"), "utf8")).key;
    const id = [...crypto.createHash("sha256").update(Buffer.from(key, "base64")).digest("hex").slice(0, 32)]
        .map((c) => String.fromCharCode(97 + parseInt(c, 16))).join("");
    const host = path.join(dir, "host.js");
    // Notes each message in host.log, and answers it {ok: true}.
    fs.writeFileSync(host, `#!${process.execPath}
const fs = require("node:fs");
let buf = Buffer.alloc(0);
process.stdin.on("data", (d) => {
    buf = Buffer.concat([buf, d]);
    while (buf.length >= 4 && buf.length >= 4 + buf.readUInt32LE(0)) {
        const end = 4 + buf.readUInt32LE(0);
        fs.appendFileSync(${JSON.stringify(path.join(dir, "host.log"))}, buf.subarray(4, end) + "\\n");
        buf = buf.subarray(end);
        const answer = Buffer.from('{"ok":true}'), size = Buffer.alloc(4);
        size.writeUInt32LE(answer.length);
        process.stdout.write(Buffer.concat([size, answer]));
    }
});
`, { mode: 0o755 });
    const hosts = path.join(dir, "profile", "NativeMessagingHosts");
    fs.mkdirSync(hosts, { recursive: true });
    fs.writeFileSync(path.join(hosts, "org.herbsdownloadmanager.hdm.json"), JSON.stringify({
        name: "org.herbsdownloadmanager.hdm", description: "TEST stand-in", path: host, type: "stdio", allowed_origins: [`chrome-extension://${id}/`],
    }));
    return path.join(dir, "profile");
}

test("the button shows, first under the pointer, on a page that hides undefined custom elements", { skip, timeout: 90000 }, async (t) => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hdm-button-"));
    // Undone last first, however far the test got: a server or a browser left running kept `node --test` from ending.
    const undo = [() => fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })];
    t.after(async () => { for (const step of undo.reverse()) await step(); });
    const clip = fs.readFileSync(path.join(root, "core", "tests", "media", "progressive", "h264-aac.mp4"));
    const server = http.createServer((request, answer) => {
        const video = request.url === "/clip.mp4";
        answer.writeHead(200, { "Content-Type": video ? "video/mp4" : "text/html" });
        answer.end(video ? clip : PAGE);
    });
    await new Promise((listening) => server.listen(0, "127.0.0.1", listening));
    undo.push(() => { server.closeAllConnections(); server.close(); });
    const data = profile(dir);
    const edge = spawn(EDGE, ["--headless=new", `--user-data-dir=${data}`, "--remote-debugging-port=0", "--no-first-run", `--load-extension=${extension}`,
        `--disable-extensions-except=${extension}`, "--disable-features=DisableLoadExtensionCommandLineSwitch", "about:blank"], { stdio: "ignore" });
    undo.push(async () => { edge.kill("SIGKILL"); await sleep(500); });
    const port = await until("Edge", () => fs.readFileSync(path.join(data, "DevToolsActivePort"), "utf8").split("\n")[0]);
    const page = await until("a tab", async () => (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === "page" && t.url === "about:blank"));
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    undo.push(() => socket.close());
    await within("DevTools", new Promise((open, fail) => { socket.onopen = open; socket.onerror = () => fail(new Error("DevTools refused")); }));
    let last = 0;
    const waiting = new Map();
    socket.onmessage = (event) => { const m = JSON.parse(event.data); waiting.get(m.id)?.(m); };
    const send = async (method, params = {}) => {
        const m = await within(method, new Promise((answered) => { waiting.set(++last, answered); socket.send(JSON.stringify({ id: last, method, params })); }));
        assert.ok(!m.error, `${method}: ${m.error?.message}`);
        return m.result;
    };
    const evaluate = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true })).result.value;
    await sleep(1500); // the extension's own start
    await send("Page.navigate", { url: `http://127.0.0.1:${server.address().port}/` });
    // The button itself is in the host's closed shadow root: DevTools sees through it.
    const button = async () => {
        const { root: tree } = await send("DOM.getDocument", { depth: -1, pierce: true });
        const find = (node, inHost) => {
            const at = node.attributes || [];
            if (inHost && at.some((a, i) => i % 2 === 0 && a === "id" && at[i + 1] === "dm")) return node;
            for (const child of [...(node.children || []), ...(node.shadowRoots || [])]) {
                const found = find(child, inHost || node.nodeName === "HERBS-DM-BUTTON");
                if (found) return found;
            }
            return null;
        };
        return find(tree, false);
    };
    let moved = 0;
    const box = await until("the button drawn", async () => {
        await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 140 + (moved++ % 2), y: 220 });
        const found = await button();
        if (!found) return null;
        // A hidden host's button still has its box, so the checks below say what's wrong with it.
        return (await send("DOM.getBoxModel", { nodeId: found.nodeId })).model.content;
    });
    const x = (box[0] + box[4]) / 2, y = (box[1] + box[5]) / 2;
    // The stand-in answered the extension, so the installed hdm was never asked.
    await until("the stand-in host to be asked", () => fs.readFileSync(path.join(dir, "host.log"), "utf8").includes('"command"'));
    assert.equal(await evaluate(`getComputedStyle(document.querySelector("herbs-dm-button")).visibility`), "visible", "the host is visible");
    assert.equal(await evaluate(`document.elementFromPoint(${x}, ${y})?.tagName`), "HERBS-DM-BUTTON", "the button is first under the pointer");
});
