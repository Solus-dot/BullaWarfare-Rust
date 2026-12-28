"use strict";
// WebSocket and localStorage for the browser build. The Rust side is src/web.rs.
(function () {
    const sockets = new Map();
    const encoder = new TextEncoder();
    const decoder = new TextDecoder();
    let next_id = 1;
    let pending = null;
    let started = false;

    const read = (ptr, len) => decoder.decode(new Uint8Array(wasm_memory.buffer, ptr, len));

    // Queue text for bulla_take and report its length.
    function offer(text) {
        if (text === null || text === undefined) return -1;
        pending = encoder.encode(text);
        return pending.length;
    }

    function connect(url_ptr, url_len, hello_ptr, hello_len) {
        const id = next_id++;
        const url = read(url_ptr, url_len);
        const hello = read(hello_ptr, hello_len);
        // Each queued entry starts with "m" (server message) or "e" (error).
        const state = { socket: null, queue: [], heard: 0, polled: 0, probed: 0 };
        sockets.set(id, state);
        try {
            const socket = new WebSocket(url);
            let opened = false;
            socket.onopen = () => {
                opened = true;
                socket.send(hello);
            };
            socket.onmessage = (event) => {
                state.heard = performance.now();
                state.queue.push("m" + event.data);
            };
            socket.onclose = () => state.queue.push(opened ? "eConnection closed" : "eCannot reach the lobby server");
            state.socket = socket;
        } catch (error) {
            state.queue.push("eUse a ws:// or wss:// endpoint");
        }
        return id;
    }

    // Scripts never see the server's pings, so a quiet connection is asked for the
    // room list, and one that stays quiet is dead.
    function poll(id) {
        const state = sockets.get(id);
        if (!state) return -1;
        const now = performance.now();
        // A hidden tab is not polled; its silence proves nothing.
        if (now - state.polled > 2000 && state.heard) state.heard = now;
        state.polled = now;
        if (state.heard && state.socket.readyState === WebSocket.OPEN) {
            const quiet = now - state.heard;
            if (quiet > 40000) {
                state.heard = 0;
                state.queue.push("eConnection closed");
                state.socket.close();
            } else if (quiet > 15000 && now - state.probed > 5000) {
                state.probed = now;
                state.socket.send('{"type":"List"}');
            }
        }
        return offer(state.queue.shift());
    }

    function send(id, ptr, len) {
        const socket = sockets.get(id)?.socket;
        if (!socket || socket.readyState !== WebSocket.OPEN) return 0;
        socket.send(read(ptr, len));
        return 1;
    }

    function close(id) {
        const socket = sockets.get(id)?.socket;
        sockets.delete(id);
        if (socket) socket.close();
    }

    // Storage can be blocked (private windows, sandboxed frames); the game then
    // runs without saved preferences.
    function storage_get(key_ptr, key_len) {
        try {
            return offer(localStorage.getItem("bulla." + read(key_ptr, key_len)));
        } catch (error) {
            console.warn("Cannot load preferences", error);
            return -1;
        }
    }

    function storage_set(key_ptr, key_len, value_ptr, value_len) {
        try {
            localStorage.setItem("bulla." + read(key_ptr, key_len), read(value_ptr, value_len));
        } catch (error) {
            console.warn("Cannot save preferences", error);
        }
    }

    // Draw at one or two screen pixels for each of the page's. Phones report up to four,
    // which costs memory and leaves the pixel fonts between their whole sizes.
    const density = window.devicePixelRatio > 1.25 ? 2 : 1;
    Object.defineProperty(window, "devicePixelRatio", { get: () => density });

    const touch = () => window.matchMedia("(pointer: coarse)").matches;

    // Phones have no keyboard to type into the game with.
    function prompt(question_ptr, question_len, value_ptr, value_len) {
        return offer(window.prompt(read(question_ptr, question_len), read(value_ptr, value_len)));
    }

    // Browsers play no sound until the visitor clicks or presses a key, so the
    // game waits behind a start screen and the music begins with it.
    function ready() {
        // The engine measures the canvas only when the window says it resized, which a phone
        // says before the page has settled after turning or going full screen. A stale size
        // puts every touch in the wrong place, so follow the canvas itself.
        new ResizeObserver(() => window.onresize()).observe(document.querySelector("#glcanvas"));
        const gate = document.querySelector("#loading");
        gate.textContent = "";
        gate.setAttribute("aria-label", "Click or press any key to start");
        gate.classList.add("ready");
        const start = (event) => {
            // Escape and browser shortcuts do not unlock sound.
            if (event.type === "keydown" && (event.key === "Escape" || event.ctrlKey || event.metaKey || event.altKey)) return;
            // The game must not act on the key that dismisses this screen.
            event.preventDefault();
            event.stopImmediatePropagation();
            // An iPhone on silent mutes a page's sound unless the page says it is playing
            // media. Only Safari has this; it must be said before the sound starts.
            if (touch() && navigator.audioSession) navigator.audioSession.type = "playback";
            audio_context.resume();
            started = true;
            if (touch()) {
                // The most room a phone can give, where it allows it (not on iPhones).
                document.documentElement.requestFullscreen?.()
                    ?.then(() => screen.orientation.lock?.("landscape"))
                    ?.catch(() => {});
                // A phone silences the game when it looks away; the next touch brings it back.
                window.addEventListener("touchend", () => audio_context.resume(), true);
            }
            window.removeEventListener("keydown", start, true);
            gate.remove();
            document.querySelector("#glcanvas").focus();
        };
        window.addEventListener("keydown", start, true);
        gate.addEventListener("click", start);
    }

    miniquad_add_plugin({
        name: "bulla",
        version: 3,
        register_plugin(importObject) {
            Object.assign(importObject.env, {
                bulla_ws_connect: connect,
                bulla_ws_send: send,
                bulla_ws_poll: poll,
                bulla_ws_close: close,
                bulla_storage_get: storage_get,
                bulla_storage_set: storage_set,
                bulla_take: (ptr) => new Uint8Array(wasm_memory.buffer, ptr, pending.length).set(pending),
                bulla_ready: ready,
                bulla_started: () => (started ? 1 : 0),
                bulla_touch: () => (touch() ? 1 : 0),
                bulla_prompt: prompt,
            });
        },
    });
})();
