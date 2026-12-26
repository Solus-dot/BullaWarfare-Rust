use bulla_warfare::{battle, protocol, wire};
use protocol::{Event, Phase, Request, Room};
use std::{
    collections::HashMap,
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, SyncSender},
    },
    time::{Duration, Instant},
};

struct Peer {
    send: SyncSender<Event>,
    name: Option<String>,
    room: Option<String>,
    connected: Instant,
}
struct HostedRoom {
    view: Room,
    peers: [Option<u64>; 2],
    moves: [Option<usize>; 2],
    countdown: Option<Instant>,
    battle: Option<battle::Battle>,
}
enum Input {
    Connected(u64, SyncSender<Event>),
    Message(u64, Request),
    Closed(u64),
}
struct Server {
    peers: HashMap<u64, Peer>,
    rooms: HashMap<String, HostedRoom>,
    roster: Vec<battle::Character>,
}

impl Server {
    fn send(&mut self, id: u64, event: Event) {
        if self
            .peers
            .get(&id)
            .is_some_and(|p| p.send.try_send(event).is_err())
        {
            self.leave(id, "Connection is too slow");
            self.peers.remove(&id);
        }
    }
    fn room_update(&mut self, code: &str) {
        if let Some(room) = self.rooms.get(code) {
            let peers = room.peers;
            let view = room.view.clone();
            for (seat, peer) in peers.into_iter().enumerate() {
                if let Some(id) = peer {
                    self.send(
                        id,
                        Event::Room {
                            room: view.clone(),
                            seat,
                        },
                    );
                }
            }
        }
    }
    fn leave(&mut self, id: u64, reason: &str) {
        let code = self.peers.get_mut(&id).and_then(|p| p.room.take());
        let Some(code) = code else {
            return;
        };
        let Some(mut room) = self.rooms.remove(&code) else {
            return;
        };
        if room.peers[0] == Some(id) || room.view.phase != Phase::Lobby {
            for other in room.peers.into_iter().flatten().filter(|p| *p != id) {
                if let Some(p) = self.peers.get_mut(&other) {
                    p.room = None;
                }
                self.send(
                    other,
                    Event::Left {
                        reason: reason.into(),
                    },
                );
            }
        } else {
            room.peers[1] = None;
            room.view.players[1] = None;
            room.view.phase = Phase::Lobby;
            room.view.ready = [false; 2];
            room.view.selected = [None; 2];
            room.view.submitted = [false; 2];
            room.moves = [None; 2];
            room.countdown = None;
            room.battle = None;
            self.rooms.insert(code.clone(), room);
            self.room_update(&code);
        }
    }
    fn request(&mut self, id: u64, request: Request) -> Result<(), String> {
        let peer = self.peers.get(&id).ok_or("Unknown player")?;
        if let Request::Hello { version, name } = request {
            if peer.name.is_some() || version != protocol::VERSION || !protocol::valid_name(&name) {
                return Err("Invalid name or incompatible game version".into());
            }
            self.peers.get_mut(&id).ok_or("Unknown player")?.name = Some(name);
            self.send(id, Event::Welcome);
            return Ok(());
        }
        let name = peer.name.clone().ok_or("Introduce yourself first")?;
        let code = peer.room.clone();
        match request {
            Request::List => {
                let rooms = self
                    .rooms
                    .values()
                    .filter(|r| {
                        !r.view.private && r.view.phase == Phase::Lobby && r.peers[1].is_none()
                    })
                    .map(|r| r.view.clone())
                    .collect();
                self.send(id, Event::Rooms { rooms });
            }
            Request::Create {
                name: room_name,
                private,
            } => {
                if code.is_some()
                    || !protocol::valid_name(&room_name)
                    || self.rooms.len() >= protocol::MAX_ROOMS
                {
                    return Err("Cannot create room".into());
                }
                let code = loop {
                    let candidate: String = (0..6)
                        .map(|_| char::from(b'A' + rand::random_range(0..26)))
                        .collect();
                    if !self.rooms.contains_key(&candidate) {
                        break candidate;
                    }
                };
                let room = Room {
                    code: code.clone(),
                    name: room_name,
                    private,
                    players: [Some(name), None],
                    selected: [None; 2],
                    ready: [false; 2],
                    submitted: [false; 2],
                    phase: Phase::Lobby,
                    round: 0,
                };
                self.rooms.insert(
                    code.clone(),
                    HostedRoom {
                        view: room,
                        peers: [Some(id), None],
                        moves: [None; 2],
                        countdown: None,
                        battle: None,
                    },
                );
                self.peers.get_mut(&id).ok_or("Unknown player")?.room = Some(code.clone());
                self.room_update(&code);
            }
            Request::Join { code: wanted } => {
                if code.is_some() || wanted.len() != 6 {
                    return Err("Invalid room code".into());
                }
                let wanted = wanted.to_ascii_uppercase();
                let room = self.rooms.get_mut(&wanted).ok_or("Room not found")?;
                if room.peers[1].is_some() || room.view.phase != Phase::Lobby {
                    return Err("Room is full or already playing".into());
                }
                room.peers[1] = Some(id);
                room.view.players[1] = Some(name);
                self.peers.get_mut(&id).ok_or("Unknown player")?.room = Some(wanted.clone());
                self.room_update(&wanted);
            }
            Request::Leave => {
                self.leave(id, "Opponent left the room");
                self.send(
                    id,
                    Event::Left {
                        reason: "You left the room".into(),
                    },
                );
            }
            request => {
                let code = code.ok_or("Join a room first")?;
                let room = self.rooms.get_mut(&code).ok_or("Room not found")?;
                let seat = if room.peers[0] == Some(id) {
                    0
                } else if room.peers[1] == Some(id) {
                    1
                } else {
                    return Err("Not a room member".into());
                };
                match request {
                    Request::Kick if seat == 0 => {
                        let guest = room.peers[1].ok_or("No guest to remove")?;
                        self.leave(guest, "Removed by host");
                        self.send(
                            guest,
                            Event::Left {
                                reason: "Removed by host".into(),
                            },
                        );
                    }
                    Request::Start
                        if seat == 0
                            && room.view.phase == Phase::Lobby
                            && room.peers[1].is_some() =>
                    {
                        room.view.phase = Phase::Selection;
                        self.room_update(&code);
                    }
                    Request::Select { character }
                        if room.view.phase == Phase::Selection
                            && !room.view.ready[seat]
                            && character < self.roster.len() =>
                    {
                        room.view.selected[seat] = Some(character);
                        self.room_update(&code);
                    }
                    Request::Ready { ready }
                        if room.view.phase == Phase::Selection
                            && room.view.selected[seat].is_some() =>
                    {
                        room.view.ready[seat] = ready;
                        if room.view.ready == [true; 2] {
                            room.view.phase = Phase::Countdown;
                            room.countdown = Some(Instant::now());
                        }
                        self.room_update(&code);
                    }
                    Request::Move { round, index }
                        if room.view.phase == Phase::Battle
                            && round == room.view.round
                            && index < 4
                            && room.moves[seat].is_none() =>
                    {
                        room.moves[seat] = Some(index);
                        room.view.submitted[seat] = true;
                        if let [Some(a), Some(b)] = room.moves {
                            let battle = room.battle.as_mut().ok_or("No battle in progress")?;
                            battle.online_round([a, b], &self.roster, |max| {
                                rand::random_range(0..max)
                            });
                            room.view.round = room
                                .view
                                .round
                                .checked_add(1)
                                .ok_or("Round limit reached")?;
                            room.moves = [None; 2];
                            room.view.submitted = [false; 2];
                            if battle.winner.is_some() {
                                room.view.phase = Phase::Finished;
                            }
                            let battle = battle.clone();
                            let round = room.view.round;
                            let peers = room.peers;
                            for peer in peers.into_iter().flatten() {
                                self.send(
                                    peer,
                                    Event::Battle {
                                        round,
                                        battle: battle.clone(),
                                    },
                                );
                            }
                        }
                        self.room_update(&code);
                    }
                    Request::ReturnLobby if room.view.phase == Phase::Finished => {
                        let peers = room.peers;
                        self.rooms.remove(&code);
                        for peer in peers.into_iter().flatten() {
                            if let Some(p) = self.peers.get_mut(&peer) {
                                p.room = None;
                            }
                            self.send(
                                peer,
                                Event::Left {
                                    reason: "Returning to lobby...".into(),
                                },
                            );
                        }
                    }
                    _ => return Err("Action is not allowed now".into()),
                }
            }
        }
        Ok(())
    }

    fn tick(&mut self) {
        let expired: Vec<_> = self
            .peers
            .iter()
            .filter(|(_, p)| p.name.is_none() && p.connected.elapsed() > Duration::from_secs(10))
            .map(|(&id, _)| id)
            .collect();
        for id in expired {
            self.peers.remove(&id);
        }
        let codes: Vec<_> = self
            .rooms
            .iter()
            .filter(|(_, r)| r.countdown.is_some())
            .map(|(c, _)| c.clone())
            .collect();
        for code in codes {
            if let Some(room) = self.rooms.get_mut(&code)
                && let Some(start) = room.countdown
            {
                let elapsed = start.elapsed().as_secs();
                let peers = room.peers;
                if elapsed >= 4 {
                    let [Some(a), Some(b)] = room.view.selected else {
                        continue;
                    };
                    room.countdown = None;
                    room.view.phase = Phase::Battle;
                    room.battle = Some(battle::Battle::new([a, b], &self.roster));
                    for peer in peers.into_iter().flatten() {
                        self.send(peer, Event::Started { selected: [a, b] });
                    }
                    self.room_update(&code);
                } else {
                    let seconds = 3 - elapsed as u8;
                    for peer in peers.into_iter().flatten() {
                        self.send(peer, Event::Countdown { seconds });
                    }
                }
            }
        }
    }
}

fn connection(stream: TcpStream, id: u64, central: SyncSender<Input>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let socket = tungstenite::accept_with_config(stream, Some(wire::config()));
    if let Ok(socket) = socket {
        if socket.get_ref().set_nonblocking(true).is_err() {
            return;
        }
        let (send, receive) = mpsc::sync_channel(64);
        if central.send(Input::Connected(id, send)).is_err() {
            return;
        }
        wire::pump(socket, receive, |request| match request {
            Ok(request) => central.try_send(Input::Message(id, request)).is_ok(),
            Err(_) => {
                let _ = central.send(Input::Closed(id));
                false
            }
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:8787".into());
    let listener = TcpListener::bind(&address)?;
    listener.set_nonblocking(true)?;
    let (send, receive) = mpsc::sync_channel(512);
    let count = Arc::new(AtomicUsize::new(0));
    let mut next_id = 0;
    let mut server = Server {
        peers: HashMap::new(),
        rooms: HashMap::new(),
        roster: battle::load_characters(include_str!("../../assets/characters.json"))?,
    };
    let mut tick = Instant::now();
    println!("BullaWarfare lobby and relay listening at ws://{address}");
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if count.load(Ordering::Relaxed) < protocol::MAX_CLIENTS {
                    next_id += 1;
                    let id = next_id;
                    let count = Arc::clone(&count);
                    count.fetch_add(1, Ordering::Relaxed);
                    let send = send.clone();
                    std::thread::spawn(move || {
                        connection(stream, id, send);
                        count.fetch_sub(1, Ordering::Relaxed);
                    });
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.into()),
        }
        match receive.recv_timeout(Duration::from_millis(10)) {
            Ok(Input::Connected(id, send)) => {
                server.peers.insert(
                    id,
                    Peer {
                        send,
                        name: None,
                        room: None,
                        connected: Instant::now(),
                    },
                );
            }
            Ok(Input::Closed(id)) => {
                server.leave(id, "Opponent disconnected");
                server.peers.remove(&id);
            }
            Ok(Input::Message(id, request)) => {
                if let Err(message) = server.request(id, request) {
                    server.send(id, Event::Error { message });
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
        if tick.elapsed() >= Duration::from_secs(1) {
            server.tick();
            tick = Instant::now();
        }
    }
}
