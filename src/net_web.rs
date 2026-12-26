//! Browser counterpart of net.rs.

use crate::web;
use bulla_warfare::protocol::{Event, Request, VERSION};

pub struct Connection {
    id: i32,
}

impl Connection {
    pub fn connect(endpoint: String, name: String) -> Self {
        let hello = serde_json::to_string(&Request::Hello {
            version: VERSION.into(),
            name,
        })
        .expect("a Hello request always serializes");
        Self {
            id: web::ws_connect(&endpoint, &hello),
        }
    }

    pub fn send(&self, request: Request) -> bool {
        serde_json::to_string(&request).is_ok_and(|text| web::ws_send(self.id, &text))
    }

    pub fn poll(&self) -> Option<Result<Event, String>> {
        Some(match web::ws_poll(self.id)? {
            Ok(text) => serde_json::from_str(&text).map_err(|_| "Invalid message".into()),
            Err(error) => Err(error),
        })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        web::ws_close(self.id);
    }
}
