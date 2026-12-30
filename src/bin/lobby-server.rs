use bulla_warfare::{battle, protocol, wire};
use protocol::{Event, Phase, Request, Room};
use std::{
    collections::{HashMap, VecDeque},
    io::{self, Read, Write},
    net::{IpAddr, Shutdown, TcpListener, TcpStream},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, SyncSender},
    },
    time::{Duration, Instant},
};
use tungstenite::handshake::server::Request as Handshake;

/// Connections one internet address may hold; friends behind one router share it.
const MAX_PER_ADDRESS: usize = 8;
/// Rooms one address may host at once, so a few cannot take every room.
const MAX_ROOMS_PER_ADDRESS: usize = 4;
/// Connections still shaking hands. Past this the oldest is closed, so silent ones
/// cannot take every place.
const MAX_PENDING: usize = 32;
/// How long a silent connection lasts before it has introduced itself, and after.
const HELLO_TIME: Duration = Duration::from_secs(10);
const IDLE_TIME: Duration = Duration::from_secs(15 * 60);
/// Bytes a connection may send per second. Real players send a few hundred.
const BYTES_PER_SECOND: usize = 131_072;
/// Wrong room codes one address may try in `MISS_TIME` before it may not join at all until
/// that has passed, so private rooms cannot be found by guessing. Counted by address,
/// because a guesser can always reconnect.
const MAX_MISSES: u8 = 5;
const MISS_TIME: Duration = Duration::from_secs(60);

struct Peer {
    send: SyncSender<Event>,
    name: Option<String>,
    room: Option<String>,
    address: Option<IpAddr>,
    /// When the last request arrived, or the connection opened.
    active: Instant,
}
struct HostedRoom {
    view: Room,
    peers: [Option<u64>; 2],
    countdown: Option<Instant>,
    battle: Option<battle::Battle>,
}
enum Input {
    Connected(u64, Option<IpAddr>, SyncSender<Event>),
    Message(u64, Request),
    Closed(u64),
}
struct Server {
    peers: HashMap<u64, Peer>,
    rooms: HashMap<String, HostedRoom>,
    roster: Vec<battle::Character>,
    /// Peers that stopped taking messages, dropped once the current work is done.
    stuck: Vec<u64>,
    /// Wrong room codes by address, and when the count began.
    misses: HashMap<IpAddr, (u8, Instant)>,
}

impl Server {
    fn send(&mut self, id: u64, event: Event) {
        if self
            .peers
            .get(&id)
            .is_some_and(|p| p.send.try_send(event).is_err())
        {
            self.stuck.push(id);
        }
    }
    /// Takes in a connection that has shaken hands, if there is a place for it. Dropping
    /// `send` closes it.
    fn admit(&mut self, id: u64, address: Option<IpAddr>, send: SyncSender<Event>) {
        let mine = self
            .peers
            .values()
            .filter(|p| address.is_some() && p.address == address)
            .count();
        if mine >= MAX_PER_ADDRESS {
            return;
        }
        if self.peers.len() >= protocol::MAX_CLIENTS {
            let Some(spare) = self.spare(mine) else {
                return;
            };
            self.drop_peer(spare, "Server is full");
        }
        if let Some(address) = address {
            println!("Player connected from {address}");
        }
        self.peers.insert(
            id,
            Peer {
                send,
                name: None,
                room: None,
                address,
                active: Instant::now(),
            },
        );
    }
    /// When every place is taken, the one to give up for a newcomer whose address holds
    /// `mine`: one of whichever address holds the most, if that is more than the newcomer
    /// would, so one crowd cannot shut everyone else out. The least busy goes first: no
    /// room, then a waiting room, and a match last.
    fn spare(&self, mine: usize) -> Option<u64> {
        let mut held: HashMap<IpAddr, usize> = HashMap::new();
        for ip in self.peers.values().filter_map(|p| p.address) {
            *held.entry(ip).or_default() += 1;
        }
        let (most, _) = held
            .into_iter()
            .max_by_key(|&(_, count)| count)
            .filter(|&(_, count)| count > mine + 1)?;
        self.peers
            .iter()
            .filter(|(_, p)| p.address == Some(most))
            .min_by_key(|(_, p)| {
                let room = p.room.as_ref().and_then(|code| self.rooms.get(code));
                let busy = room.map_or(0, |r| match r.view.phase {
                    Phase::Lobby => 1,
                    Phase::Selection | Phase::Countdown | Phase::Finished => 2,
                    Phase::Battle => 3,
                });
                (busy, p.active)
            })
            .map(|(&id, _)| id)
    }
    fn drop_peer(&mut self, id: u64, reason: &str) {
        self.leave(id, reason);
        self.peers.remove(&id);
    }
    /// Not done inside `send`: its callers are part way through updating a room.
    fn drop_stuck(&mut self) {
        while let Some(id) = self.stuck.pop() {
            self.drop_peer(id, "Connection is too slow");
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
            room.countdown = None;
            room.battle = None;
            self.rooms.insert(code.clone(), room);
            self.room_update(&code);
        }
    }
    fn request(&mut self, id: u64, request: Request) -> Result<(), String> {
        let peer = self.peers.get(&id).ok_or("Unknown player")?;
        if let Request::Hello { version, name } = request {
            if version != protocol::VERSION {
                return Err("Game and server differ: restart the server, reload the page".into());
            }
            if peer.name.is_some() || !protocol::valid_name(&name) {
                return Err("Invalid name".into());
            }
            self.peers.get_mut(&id).ok_or("Unknown player")?.name = Some(name);
            self.send(id, Event::Welcome);
            return Ok(());
        }
        let name = peer.name.clone().ok_or("Introduce yourself first")?;
        let code = peer.room.clone();
        let address = peer.address;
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
                let hosted = self
                    .rooms
                    .values()
                    .filter_map(|r| self.peers.get(&r.peers[0]?))
                    .filter(|p| address.is_some() && p.address == address)
                    .count();
                if hosted >= MAX_ROOMS_PER_ADDRESS {
                    return Err("Too many rooms from your network".into());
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
                    phase: Phase::Lobby,
                    round: 0,
                };
                self.rooms.insert(
                    code.clone(),
                    HostedRoom {
                        view: room,
                        peers: [Some(id), None],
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
                if address
                    .and_then(|ip| self.misses.get(&ip))
                    .is_some_and(|&(count, since)| {
                        count >= MAX_MISSES && since.elapsed() < MISS_TIME
                    })
                {
                    return Err("Too many wrong codes: wait a minute".into());
                }
                let wanted = wanted.to_ascii_uppercase();
                let Some(room) = self.rooms.get_mut(&wanted) else {
                    if let Some(ip) = address {
                        let (count, since) = self.misses.entry(ip).or_insert((0, Instant::now()));
                        if since.elapsed() >= MISS_TIME {
                            (*count, *since) = (0, Instant::now());
                        }
                        *count = count.saturating_add(1);
                    }
                    return Err("Room not found".into());
                };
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
                        reason: String::new(),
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
                    Request::Kick if seat == 0 && room.view.phase == Phase::Lobby => {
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
                        // Repeating a choice must not repeat messages to the opponent.
                        if room.view.selected[seat] != Some(character) {
                            room.view.selected[seat] = Some(character);
                            self.room_update(&code);
                        }
                    }
                    Request::Ready { ready }
                        if room.view.phase == Phase::Selection
                            && room.view.selected[seat].is_some() =>
                    {
                        if room.view.ready[seat] != ready {
                            room.view.ready[seat] = ready;
                            if room.view.ready == [true; 2] {
                                room.view.phase = Phase::Countdown;
                                room.countdown = Some(Instant::now());
                            }
                            self.room_update(&code);
                        }
                    }
                    Request::Move { round, index }
                        if room.view.phase == Phase::Battle
                            && round == room.view.round
                            && index <= battle::GUARD =>
                    {
                        let battle = room.battle.as_mut().ok_or("No battle in progress")?;
                        if battle.turn != seat {
                            return Err("It is not your turn".into());
                        }
                        if !battle.allowed(index, &self.roster) {
                            return Err("You cannot use that right now".into());
                        }
                        battle.act(index, &self.roster, |max| rand::random_range(0..max));
                        room.view.round = room
                            .view
                            .round
                            .checked_add(1)
                            .ok_or("Round limit reached")?;
                        if battle.winner.is_some() {
                            room.view.phase = Phase::Finished;
                            // From here `ready` records who wants another round.
                            room.view.ready = [false; 2];
                        }
                        let battle = battle.clone();
                        let round = room.view.round;
                        for peer in room.peers.into_iter().flatten() {
                            self.send(
                                peer,
                                Event::Battle {
                                    round,
                                    battle: battle.clone(),
                                },
                            );
                        }
                        self.room_update(&code);
                    }
                    Request::Rematch if room.view.phase == Phase::Finished => {
                        // Repeating a request must not repeat messages to the opponent.
                        if room.view.ready[seat] {
                            return Ok(());
                        }
                        room.view.ready[seat] = true;
                        if room.view.ready == [true; 2]
                            && let [Some(a), Some(b)] = room.view.selected
                        {
                            room.view.phase = Phase::Battle;
                            room.view.round = 0;
                            room.battle = Some(battle::Battle::new([a, b], &self.roster));
                            for peer in room.peers.into_iter().flatten() {
                                self.send(peer, Event::Started { selected: [a, b] });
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
                            let reason = if peer == id {
                                String::new()
                            } else {
                                "Opponent returned to the lobby".into()
                            };
                            self.send(peer, Event::Left { reason });
                        }
                    }
                    _ => return Err("Action is not allowed now".into()),
                }
            }
        }
        Ok(())
    }

    fn tick(&mut self) {
        self.misses
            .retain(|_, (_, since)| since.elapsed() < MISS_TIME);
        let expired: Vec<_> = self
            .peers
            .iter()
            .filter(|(_, p)| {
                let allowed = if p.name.is_some() {
                    IDLE_TIME
                } else {
                    HELLO_TIME
                };
                p.active.elapsed() > allowed
            })
            .map(|(&id, _)| id)
            .collect();
        for id in expired {
            self.drop_peer(id, "Opponent was away too long");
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

/// A socket with a budget: bytes per second, and a deadline for the handshake.
/// Both count raw reads, so fragments and trickles cannot slip past.
struct Metered {
    stream: TcpStream,
    window: Instant,
    used: usize,
    deadline: Option<Instant>,
}

impl Read for Metered {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.deadline.is_some_and(|d| Instant::now() > d) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if self.window.elapsed() >= Duration::from_secs(1) {
            self.window = Instant::now();
            self.used = 0;
        }
        let read = self.stream.read(buffer)?;
        self.used += read;
        if self.used > BYTES_PER_SECOND {
            return Err(io::Error::other("Too much data"));
        }
        Ok(read)
    }
}

impl Write for Metered {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream.write(buffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// Whose connection this is, for the per-address limit. Behind a proxy on this
/// machine (Tailscale Funnel) that is the address the proxy forwards; a local
/// connection without one is not limited.
fn address(peer: Option<IpAddr>, forwarded: Option<&str>) -> Option<IpAddr> {
    match peer {
        Some(ip) if ip.is_loopback() => forwarded?.rsplit(',').next()?.trim().parse().ok(),
        ip => ip,
    }
}

fn connection(stream: TcpStream, id: u64, central: SyncSender<Input>) {
    // macOS hands the listener's non-blocking mode to accepted sockets, which would
    // fail any handshake whose request has not arrived yet.
    if stream.set_nonblocking(false).is_err() {
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let peer = stream.peer_addr().ok().map(|a| a.ip());
    let mut forwarded = None;
    let metered = Metered {
        stream,
        window: Instant::now(),
        used: 0,
        deadline: Some(Instant::now() + HELLO_TIME),
    };
    #[allow(clippy::result_large_err)] // The callback type is tungstenite's.
    let socket = tungstenite::accept_hdr_with_config(
        metered,
        |request: &Handshake, response| {
            forwarded = request
                .headers()
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            Ok(response)
        },
        Some(wire::config()),
    );
    if let Ok(mut socket) = socket {
        socket.get_mut().deadline = None;
        if socket.get_ref().stream.set_nonblocking(true).is_err() {
            return;
        }
        let (send, receive) = mpsc::sync_channel(64);
        let address = address(peer, forwarded.as_deref());
        if central.send(Input::Connected(id, address, send)).is_err() {
            return;
        }
        // A full queue makes this thread wait, rather than cutting its player off.
        wire::pump(socket, receive, Some(60), |request| match request {
            Ok(request) => central.send(Input::Message(id, request)).is_ok(),
            Err(reason) => {
                println!("Connection {id} ended: {reason}");
                let _ = central.send(Input::Closed(id));
                false
            }
        });
    } else {
        let _ = central.send(Input::Closed(id));
    }
}

/// `lobby-server [ADDRESS] [--local]`: serves, and publishes the port with
/// Tailscale Funnel unless told to stay local.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut address = "127.0.0.1:8787".to_owned();
    let mut local = false;
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--local" => local = true,
            _ => address = argument,
        }
    }
    let listener = TcpListener::bind(&address)?;
    listener.set_nonblocking(true)?;
    let (send, receive) = mpsc::sync_channel(512);
    let count = Arc::new(AtomicUsize::new(0));
    let mut next_id = 0;
    let mut server = Server {
        peers: HashMap::new(),
        rooms: HashMap::new(),
        roster: battle::load_characters()?,
        stuck: Vec::new(),
        misses: HashMap::new(),
    };
    // Connections not yet through the handshake, oldest first.
    let mut pending: VecDeque<(u64, TcpStream)> = VecDeque::new();
    let mut tick = Instant::now();
    println!("BullaWarfare lobby and relay listening at ws://{address}");
    // Started only once the port is ours. It shares the terminal, so Ctrl+C or
    // closing the window stops it along with the server.
    let mut funnel = if local {
        None
    } else {
        let port = listener.local_addr()?.port().to_string();
        let child = Command::new("tailscale")
            .args(["funnel", &port])
            .spawn()
            .map_err(|e| format!("Cannot run tailscale ({e}). Use --local to go without."))?;
        Some(child)
    };
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                // Room to shake hands even when full: only then is the address known, and
                // with it whether to make a place.
                if count.load(Ordering::Relaxed) < protocol::MAX_CLIENTS + MAX_PENDING {
                    next_id += 1;
                    let id = next_id;
                    if let Ok(watch) = stream.try_clone() {
                        pending.push_back((id, watch));
                    }
                    if pending.len() > MAX_PENDING
                        && let Some((_, oldest)) = pending.pop_front()
                    {
                        // Its thread sees the socket close and gives up its place.
                        let _ = oldest.shutdown(Shutdown::Both);
                    }
                    let count = Arc::clone(&count);
                    count.fetch_add(1, Ordering::Relaxed);
                    let send = send.clone();
                    std::thread::spawn(move || {
                        connection(stream, id, send);
                        count.fetch_sub(1, Ordering::Relaxed);
                    });
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            // Running out of files or an aborted connection passes; matches must not end.
            Err(e) => {
                eprintln!("Cannot accept a connection: {e}");
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        match receive.recv_timeout(Duration::from_millis(10)) {
            Ok(Input::Connected(id, address, send)) => {
                pending.retain(|(waiting, _)| *waiting != id);
                server.admit(id, address, send);
            }
            Ok(Input::Closed(id)) => {
                pending.retain(|(waiting, _)| *waiting != id);
                server.drop_peer(id, "Opponent disconnected");
            }
            Ok(Input::Message(id, request)) => {
                if let Some(peer) = server.peers.get_mut(&id) {
                    peer.active = Instant::now();
                    if let Err(message) = server.request(id, request) {
                        server.send(id, Event::Error { message });
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
        if tick.elapsed() >= Duration::from_secs(1) {
            server.tick();
            tick = Instant::now();
            // Without it nobody outside can reach the server.
            if let Some(funnel) = &mut funnel
                && funnel.try_wait()?.is_some()
            {
                return Err("Tailscale Funnel stopped. Use --local to go without.".into());
            }
        }
        server.drop_stuck();
    }
}
