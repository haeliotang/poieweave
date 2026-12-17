// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::quorum_protocol::{AcceptedValue, Acceptor, CommitOutcome};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

struct ServerState {
    acceptor: Acceptor,
    accepted_log: Vec<AcceptedValue>,
}

fn start_acceptor(id: &'static str, connections: usize) -> (SocketAddr, Arc<Mutex<ServerState>>, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("addr");
    let state = Arc::new(Mutex::new(ServerState { acceptor: Acceptor::new(id), accepted_log: Vec::new() }));
    let shared = state.clone();
    let handle = thread::spawn(move || {
        for _ in 0..connections {
            let (stream, _) = listener.accept().expect("accept");
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let mut line = String::new();
            reader.read_line(&mut line).expect("read");
            let request: serde_json::Value = serde_json::from_str(line.trim()).expect("json");
            let height = request["height"].as_u64().expect("height");
            let value = request["value"].as_str().expect("value");
            let mut guard = shared.lock().expect("lock");
            let mut response = serde_json::Map::new();
            match request["msg"].as_str() {
                Some("promise") => {
                    if let Some(ack) = guard.acceptor.promise(height) {
                        response.insert("ok".into(), true.into());
                        response.insert("accepted".into(), serde_json::to_value(ack.accepted).unwrap());
                    } else {
                        response.insert("ok".into(), false.into());
                    }
                }
                Some("accept") => {
                    let ok = guard.acceptor.accept(height, value);
                    if ok {
                        guard.accepted_log.push(AcceptedValue { height, value: value.into() });
                    }
                    response.insert("ok".into(), ok.into());
                }
                other => panic!("unknown message {other:?}"),
            }
            let mut writer = stream;
            writer.write_all(serde_json::to_string(&response).unwrap().as_bytes()).expect("write");
            writer.write_all(b"\n").expect("newline");
            writer.flush().expect("flush");
        }
    });
    (address, state, handle)
}

fn request(address: SocketAddr, message: serde_json::Value) -> serde_json::Value {
    let mut stream = TcpStream::connect(address).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(5))).expect("timeout");
    stream.write_all(serde_json::to_string(&message).unwrap().as_bytes()).expect("write");
    stream.write_all(b"\n").expect("newline");
    stream.flush().expect("flush");
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).expect("read");
    serde_json::from_str(line.trim()).expect("response")
}

/// Runs the two-phase protocol over real TCP sockets. Only reachable acceptors
/// are passed in; the caller models partitions by omitting addresses.
fn leader_over_tcp(addresses: &[SocketAddr], quorum: usize, height: u64, proposed: &str) -> CommitOutcome {
    if addresses.len() < quorum {
        return CommitOutcome::NoQuorum { promises: 0, accepts: 0 };
    }
    let mut acks = Vec::new();
    for address in addresses {
        let response = request(*address, serde_json::json!({"msg": "promise", "height": height, "value": proposed}));
        if response["ok"].as_bool() == Some(true) {
            let accepted: Option<AcceptedValue> = serde_json::from_value(response["accepted"].clone()).unwrap_or(None);
            acks.push(accepted);
        }
    }
    if acks.len() < quorum {
        return CommitOutcome::NoQuorum { promises: acks.len(), accepts: 0 };
    }
    let chosen: Option<AcceptedValue> = acks.into_iter().flatten().max_by(|left, right| left.height.cmp(&right.height));
    let (value, adoptions) = match chosen {
        Some(accepted) => (accepted.value, 1usize),
        None => (proposed.to_string(), 0usize),
    };
    let mut accepts = 0usize;
    for address in addresses {
        let response = request(*address, serde_json::json!({"msg": "accept", "height": height, "value": value}));
        if response["ok"].as_bool() == Some(true) {
            accepts += 1;
        }
    }
    if accepts >= quorum {
        CommitOutcome::Committed { height, value, accepts, adoptions }
    } else {
        CommitOutcome::NoQuorum { promises: addresses.len(), accepts }
    }
}

#[test]
fn tcp_two_phase_commit_and_adoption_across_rounds() {
    let mut addresses = Vec::new();
    let mut states = Vec::new();
    let mut handles = Vec::new();
    for id in ["a", "b", "c", "d"] {
        // Two leader rounds: each round sends promise + accept per acceptor.
        let (address, state, handle) = start_acceptor(id, 4);
        addresses.push(address);
        states.push(state);
        handles.push(handle);
    }
    let first = leader_over_tcp(&addresses, 3, 1, "alpha");
    assert!(matches!(&first, CommitOutcome::Committed { value, accepts: 4, adoptions: 0, .. } if value == "alpha"));
    // Higher-ballot leader proposes beta; all promise replies expose alpha and
    // over TCP the value must be adopted before accept.
    let second = leader_over_tcp(&addresses, 3, 2, "beta");
    assert!(matches!(&second, CommitOutcome::Committed { value, accepts: 4, adoptions: 1, .. } if value == "alpha"));
    for state in &states {
        let guard = state.lock().expect("lock");
        assert!(guard.accepted_log.iter().all(|entry| entry.value == "alpha"));
        assert_eq!(guard.accepted_log.len(), 2);
    }
    for handle in handles {
        handle.join().expect("join");
    }
}

#[test]
fn tcp_two_phase_minority_partition_cannot_commit() {
    let mut addresses = Vec::new();
    let mut handles = Vec::new();
    for id in ["a", "b"] {
        // The leader sees only two reachable acceptors and returns before
        // connecting, so these acceptors expect zero requests.
        let (address, _state, handle) = start_acceptor(id, 0);
        addresses.push(address);
        handles.push(handle);
    }
    let outcome = leader_over_tcp(&addresses, 3, 1, "alpha");
    assert!(matches!(outcome, CommitOutcome::NoQuorum { promises: 0, accepts: 0 }));
    for handle in handles {
        handle.join().expect("join");
    }

    // Three reachable acceptors form a quorum even though a fourth is absent.
    let mut addresses = Vec::new();
    let mut handles = Vec::new();
    for id in ["a", "b", "c"] {
        let (address, _state, handle) = start_acceptor(id, 2);
        addresses.push(address);
        handles.push(handle);
    }
    let outcome = leader_over_tcp(&addresses, 3, 7, "alpha");
    assert!(matches!(outcome, CommitOutcome::Committed { accepts: 3, .. }));
    for handle in handles {
        handle.join().expect("join");
    }
    let _ = BTreeMap::<String, usize>::new();
}
