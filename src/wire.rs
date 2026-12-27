use serde::{Serialize, de::DeserializeOwned};
use std::{
    io::{Read, Write},
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
use tungstenite::{Error, Message, WebSocket, protocol::WebSocketConfig};

pub fn config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(65_536))
        .max_frame_size(Some(65_536))
        .max_write_buffer_size(262_144)
        // The default 128 KiB is cleared on every poll, and messages here are small.
        .read_buffer_size(4096)
}

fn blocked(error: &Error) -> bool {
    matches!(error, Error::Io(e) if e.kind() == std::io::ErrorKind::WouldBlock)
}

pub fn pump<S: Read + Write, In: DeserializeOwned, Out: Serialize>(
    mut socket: WebSocket<S>,
    outgoing: Receiver<Out>,
    // Messages accepted per second; only the server limits its peers.
    limit: Option<u32>,
    mut incoming: impl FnMut(Result<In, String>) -> bool,
) {
    let mut last_read = Instant::now();
    let mut ping = Instant::now();
    let mut count = 0;
    let mut window = Instant::now();
    let result: Result<(), String> = (|| {
        loop {
            for _ in 0..32 {
                match outgoing.try_recv() {
                    Ok(event) => {
                        let text = serde_json::to_string(&event).map_err(|e| e.to_string())?;
                        if text.len() > 65_536 {
                            return Err("Message too large".into());
                        }
                        if let Err(error) = socket.send(Message::Text(text.into()))
                            && !blocked(&error)
                        {
                            return Err(error.to_string());
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return Ok(()),
                }
            }
            for _ in 0..32 {
                match socket.read() {
                    Ok(message) => {
                        last_read = Instant::now();
                        if window.elapsed() >= Duration::from_secs(1) {
                            window = Instant::now();
                            count = 0;
                        }
                        count += 1;
                        if limit.is_some_and(|limit| count > limit) {
                            return Err("Too many messages".into());
                        }
                        match message {
                            Message::Text(text) => {
                                let decoded = serde_json::from_str(&text)
                                    .map_err(|_| "Invalid message".to_owned())?;
                                if !incoming(Ok(decoded)) {
                                    return Ok(());
                                }
                            }
                            Message::Close(_) => return Err("Connection closed".into()),
                            Message::Ping(_) | Message::Pong(_) => {}
                            _ => return Err("Unsupported message".into()),
                        }
                    }
                    Err(error) if blocked(&error) => break,
                    Err(error) => return Err(error.to_string()),
                }
            }
            if ping.elapsed() > Duration::from_secs(15) {
                if let Err(error) = socket.send(Message::Ping(Vec::new().into()))
                    && !blocked(&error)
                {
                    return Err(error.to_string());
                }
                ping = Instant::now();
            }
            if let Err(error) = socket.flush()
                && !blocked(&error)
            {
                return Err(error.to_string());
            }
            if last_read.elapsed() > Duration::from_secs(45) {
                return Err("Connection timed out".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    })();
    let _ = socket.close(None);
    let _ = incoming(Err(result
        .err()
        .unwrap_or_else(|| "Connection closed".into())));
}
