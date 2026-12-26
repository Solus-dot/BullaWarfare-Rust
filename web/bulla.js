"use strict";
// WebSocket and localStorage for the browser build. The Rust side is src/web.rs.
(function () {
    const sockets = new Map();
    const encoder = new TextEncoder();
    const decoder = new TextDecoder();
    let next_id = 1;
    let pending = null;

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
        const state = { socket: null, queue: [] };
        sockets.set(id, state);
        try {
            const socket = new WebSocket(url);
            let opened = false;
            socket.onopen = () => {
                opened = true;
                socket.send(hello);
            };
            socket.onmessage = (event) => state.queue.push("m" + event.data);
            socket.onclose = () => state.queue.push(opened ? "eConnection closed" : "eCannot reach the lobby server");
            state.socket = socket;
        } catch (error) {
            state.queue.push("eUse a ws:// or wss:// endpoint");
        }
        return id;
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

    miniquad_add_plugin({
        name: "bulla",
        version: 1,
        on_init: () => document.querySelector("#loading")?.remove(),
        register_plugin(importObject) {
            Object.assign(importObject.env, {
                bulla_ws_connect: connect,
                bulla_ws_send: send,
                bulla_ws_poll: (id) => offer(sockets.get(id)?.queue.shift()),
                bulla_ws_close: close,
                bulla_storage_get: storage_get,
                bulla_storage_set: storage_set,
                bulla_take: (ptr) => new Uint8Array(wasm_memory.buffer, ptr, pending.length).set(pending),
            });
        },
    });
})();
