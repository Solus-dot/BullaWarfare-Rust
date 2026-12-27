use bulla_warfare::{
    protocol::{Event, Request, VERSION},
    wire,
};
use std::{
    net::{IpAddr, TcpStream, ToSocketAddrs},
    sync::mpsc::{self, Receiver, SyncSender},
    time::Duration,
};
use tungstenite::{client::IntoClientRequest, stream::MaybeTlsStream};

pub struct Connection {
    send: SyncSender<Request>,
    receive: Receiver<Result<Event, String>>,
}
impl Connection {
    pub fn connect(endpoint: String, name: String) -> Self {
        let (send, requests) = mpsc::sync_channel(64);
        let (events, receive) = mpsc::sync_channel(64);
        std::thread::spawn(move || {
            let connect = || -> Result<_, String> {
                let request = endpoint.into_client_request().map_err(|e| e.to_string())?;
                let uri = request.uri();
                let secure = uri.scheme_str() == Some("wss");
                if !secure && uri.scheme_str() != Some("ws") {
                    return Err("Use a ws:// or wss:// endpoint".into());
                }
                // An IPv6 address is bracketed in a URL but not to the resolver.
                let host = uri.host().ok_or("Endpoint has no host")?;
                let host = host.trim_matches(['[', ']']);
                let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
                let mut stream = None;
                for address in (host, port)
                    .to_socket_addrs()
                    .map_err(|e| e.to_string())?
                    .take(4)
                {
                    let private = match address.ip() {
                        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
                        IpAddr::V6(ip) => {
                            ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
                        }
                    };
                    if !secure && !private {
                        return Err("Public internet servers require wss://".into());
                    }
                    if let Ok(socket) = TcpStream::connect_timeout(&address, Duration::from_secs(5))
                    {
                        stream = Some(socket);
                        break;
                    }
                }
                let stream = stream.ok_or("Cannot reach the lobby server")?;
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .map_err(|e| e.to_string())?;
                stream
                    .set_write_timeout(Some(Duration::from_secs(5)))
                    .map_err(|e| e.to_string())?;
                let (mut socket, _) = tungstenite::client_tls_with_config(
                    request,
                    stream,
                    Some(wire::config()),
                    None,
                )
                .map_err(|e| e.to_string())?;
                let hello = Request::Hello {
                    version: VERSION.into(),
                    name,
                };
                socket
                    .send(tungstenite::Message::Text(
                        serde_json::to_string(&hello)
                            .map_err(|e| e.to_string())?
                            .into(),
                    ))
                    .map_err(|e| e.to_string())?;
                match socket.get_ref() {
                    MaybeTlsStream::Plain(stream) => stream.set_nonblocking(true),
                    MaybeTlsStream::Rustls(stream) => stream.sock.set_nonblocking(true),
                    _ => return Err("Unsupported connection type".into()),
                }
                .map_err(|e| e.to_string())?;
                Ok(socket)
            };
            match connect() {
                Ok(socket) => {
                    wire::pump(socket, requests, None, |event| {
                        events.try_send(event).is_ok()
                    });
                }
                Err(error) => {
                    let _ = events.try_send(Err(error));
                }
            }
        });
        Self { send, receive }
    }
    pub fn send(&self, request: Request) -> bool {
        self.send.try_send(request).is_ok()
    }
    pub fn poll(&self) -> Option<Result<Event, String>> {
        match self.receive.try_recv() {
            Ok(event) => Some(event),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("Disconnected".into())),
        }
    }
}
