use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum NetMsg {
    Hello { name: String },
    Start { host_is_white: bool },
    Move { uci: String },
    Chat { text: String },
    Resign,
    Rematch,
}

pub enum NetEvent {
    Listening(u16),
    Connected(TcpStream),
    Msg(NetMsg),
    Disconnected,
    Error(String),
}

pub fn host(port: u16, tx: Sender<NetEvent>, cancel: Arc<AtomicBool>) {
    thread::spawn(move || {
        let listener = match TcpListener::bind(("0.0.0.0", port)) {
            Ok(l) => l,
            Err(e) => {
                let _ = tx.send(NetEvent::Error(format!("Could not listen on port {port}: {e}")));
                return;
            }
        };
        let _ = listener.set_nonblocking(true);
        let _ = tx.send(NetEvent::Listening(port));
        loop {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    run_connection(stream, tx);
                    return;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(100)),
                Err(e) => {
                    let _ = tx.send(NetEvent::Error(format!("Accept failed: {e}")));
                    return;
                }
            }
        }
    });
}

pub fn join(addr: String, tx: Sender<NetEvent>) {
    thread::spawn(move || match TcpStream::connect(&addr) {
        Ok(stream) => run_connection(stream, tx),
        Err(e) => {
            let _ = tx.send(NetEvent::Error(format!("Could not connect to {addr}: {e}")));
        }
    });
}

fn run_connection(stream: TcpStream, tx: Sender<NetEvent>) {
    let _ = stream.set_nodelay(true);
    let writer = match stream.try_clone() {
        Ok(w) => w,
        Err(e) => {
            let _ = tx.send(NetEvent::Error(e.to_string()));
            return;
        }
    };
    if tx.send(NetEvent::Connected(writer)).is_err() {
        return;
    }
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        if let Ok(msg) = serde_json::from_str::<NetMsg>(&line) {
            if tx.send(NetEvent::Msg(msg)).is_err() {
                return;
            }
        }
    }
    let _ = tx.send(NetEvent::Disconnected);
}

pub fn send(stream: &mut TcpStream, msg: &NetMsg) -> std::io::Result<()> {
    let mut s = serde_json::to_string(msg)?;
    s.push('\n');
    stream.write_all(s.as_bytes())
}


pub fn lan_ip() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_roundtrip() {
        let m = NetMsg::Move { uci: "e2e4".into() };
        let s = serde_json::to_string(&m).unwrap();
        assert_eq!(s, r#"{"t":"move","uci":"e2e4"}"#);
        assert!(matches!(serde_json::from_str::<NetMsg>(&s).unwrap(), NetMsg::Move { .. }));
    }
}
