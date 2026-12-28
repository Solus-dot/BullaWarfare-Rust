//! Calls into web/bulla.js. A function that returns text queues it in JavaScript
//! and returns its length, or -1; `take` then copies it into wasm memory.

unsafe extern "C" {
    fn bulla_ws_connect(url: *const u8, url_len: usize, hello: *const u8, hello_len: usize) -> i32;
    fn bulla_ws_send(id: i32, text: *const u8, len: usize) -> i32;
    fn bulla_ws_poll(id: i32) -> i32;
    fn bulla_ws_close(id: i32);
    fn bulla_storage_get(key: *const u8, key_len: usize) -> i32;
    fn bulla_storage_set(key: *const u8, key_len: usize, value: *const u8, value_len: usize);
    fn bulla_take(to: *mut u8);
    fn bulla_ready();
    fn bulla_started() -> i32;
    fn bulla_touch() -> i32;
    fn bulla_prompt(
        question: *const u8,
        question_len: usize,
        value: *const u8,
        value_len: usize,
    ) -> i32;
}

/// Lets the loader check that bulla.js matches this build.
#[unsafe(no_mangle)]
pub extern "C" fn bulla_crate_version() -> u32 {
    3
}

/// Whether the page is being touched rather than pointed at: a phone or tablet.
pub fn touch() -> bool {
    // SAFETY: takes no pointers.
    unsafe { bulla_touch() != 0 }
}

/// Asks for a line of text with the browser's own box. `None` if the player cancels.
pub fn prompt(question: &str, value: &str) -> Option<String> {
    // SAFETY: both strings outlive the call, and JavaScript copies them.
    take(unsafe {
        bulla_prompt(
            question.as_ptr(),
            question.len(),
            value.as_ptr(),
            value.len(),
        )
    })
}

fn take(len: i32) -> Option<String> {
    let mut bytes = vec![0; usize::try_from(len).ok()?];
    // SAFETY: bulla.js writes exactly the length it just reported.
    unsafe { bulla_take(bytes.as_mut_ptr()) };
    String::from_utf8(bytes).ok()
}

/// Opens a socket that sends `hello` once connected.
pub fn ws_connect(url: &str, hello: &str) -> i32 {
    // SAFETY: both strings outlive the call, and JavaScript copies them.
    unsafe { bulla_ws_connect(url.as_ptr(), url.len(), hello.as_ptr(), hello.len()) }
}

pub fn ws_send(id: i32, text: &str) -> bool {
    // SAFETY: the string outlives the call.
    unsafe { bulla_ws_send(id, text.as_ptr(), text.len()) != 0 }
}

/// The next server message, or `Err` once the socket has failed.
pub fn ws_poll(id: i32) -> Option<Result<String, String>> {
    // SAFETY: takes no pointers.
    let text = take(unsafe { bulla_ws_poll(id) })?;
    // The first character marks a message or an error.
    let body = text.get(1..)?.to_owned();
    Some(if text.starts_with('m') {
        Ok(body)
    } else {
        Err(body)
    })
}

/// Tells the page the game has finished loading.
pub fn ready() {
    // SAFETY: takes no pointers.
    unsafe { bulla_ready() }
}

/// Whether the player has dismissed the start screen.
pub fn started() -> bool {
    // SAFETY: takes no pointers.
    unsafe { bulla_started() != 0 }
}

pub fn ws_close(id: i32) {
    // SAFETY: takes no pointers.
    unsafe { bulla_ws_close(id) }
}

pub fn storage_get(name: &str) -> Option<String> {
    // SAFETY: the string outlives the call.
    take(unsafe { bulla_storage_get(name.as_ptr(), name.len()) })
}

pub fn storage_set(name: &str, value: &str) {
    // SAFETY: both strings outlive the call.
    unsafe { bulla_storage_set(name.as_ptr(), name.len(), value.as_ptr(), value.len()) }
}
