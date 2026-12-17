// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::quorum_certificate::{
    certify_quorum, detect_equivocation, sign_vote, verify_quorum_certificate, SignedVote,
};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

fn start_acceptor(validator: &'static str, key: Vec<u8>, connections: usize) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("addr");
    let handle = thread::spawn(move || {
        for _ in 0..connections {
            let (stream, _) = listener.accept().expect("accept");
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let mut line = String::new();
            reader.read_line(&mut line).expect("read request");
            let request: serde_json::Value = serde_json::from_str(line.trim()).expect("request json");
            let height = request["height"].as_u64().expect("height");
            let value = request["value"].as_str().expect("value");
            let vote = sign_vote(validator, &key, height, value);
            let mut writer = stream;
            let payload = serde_json::to_string(&vote).expect("vote json");
            writer.write_all(payload.as_bytes()).expect("write");
            writer.write_all(b"\n").expect("newline");
            writer.flush().expect("flush");
        }
    });
    (address, handle)
}

fn request_vote(address: SocketAddr, validator: &str, height: u64, value: &str) -> SignedVote {
    let mut stream = TcpStream::connect(address).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(5))).expect("timeout");
    let request = serde_json::json!({"validator": validator, "height": height, "value": value});
    stream.write_all(serde_json::to_string(&request).unwrap().as_bytes()).expect("write");
    stream.write_all(b"\n").expect("newline");
    stream.flush().expect("flush");
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).expect("read response");
    serde_json::from_str(line.trim()).expect("vote response")
}

fn keys(ids: &[&str]) -> BTreeMap<String, Vec<u8>> {
    ids.iter().map(|id| (id.to_string(), format!("server-key-{id}").into_bytes())).collect()
}

#[test]
fn localhost_tcp_quorum_exchange_produces_and_verifies_certificate() {
    let key_map = keys(&["a", "b", "c", "d"]);
    let mut addresses = Vec::new();
    let mut handles = Vec::new();
    for (index, id) in ["a", "b", "c"].iter().enumerate() {
        let (address, handle) = start_acceptor(id, key_map[*id].clone(), 1);
        addresses.push(address);
        handles.push(handle);
        let _ = index;
    }
    let votes: Vec<SignedVote> = addresses
        .iter()
        .enumerate()
        .map(|(index, address)| request_vote(*address, ["a", "b", "c"][index], 12, "commit-blue"))
        .collect();
    let certificate = certify_quorum(12, "commit-blue", votes, &key_map, 3).expect("tcp certificate");
    verify_quorum_certificate(&certificate, &key_map, 3).expect("verify certificate");
    // Validator d never ran: 3-of-4 is still a quorum, and no equivocation exists.
    assert!(detect_equivocation(&certificate.votes).is_empty());
    for handle in handles {
        handle.join().expect("acceptor join");
    }

    // Only two acceptors: below 3-of-4 quorum, no certificate can be formed.
    let mut short = Vec::new();
    let mut short_handles = Vec::new();
    for id in ["a", "b"] {
        let (address, handle) = start_acceptor(id, key_map[id].clone(), 1);
        short.push(address);
        short_handles.push(handle);
    }
    let short_votes: Vec<SignedVote> =
        short.iter().map(|address| request_vote(*address, "a", 12, "commit-blue")).collect();
    assert!(certify_quorum(12, "commit-blue", short_votes, &key_map, 3).is_err());
    for handle in short_handles {
        handle.join().expect("short acceptor join");
    }
}

#[test]
fn localhost_tcp_conflicting_quorums_expose_double_signers() {
    let key_map = keys(&["a", "b", "c", "d"]);
    let mut addresses = Vec::new();
    let mut handles = Vec::new();
    for id in ["a", "b", "c"] {
        let (address, handle) = start_acceptor(id, key_map[id].clone(), 2);
        addresses.push(address);
        handles.push(handle);
    }
    let mut all_votes = Vec::new();
    for value in ["alpha", "beta"] {
        let votes: Vec<SignedVote> = addresses
            .iter()
            .enumerate()
            .map(|(index, address)| request_vote(*address, ["a", "b", "c"][index], 7, value))
            .collect();
        let certificate = certify_quorum(7, value, votes.clone(), &key_map, 3).expect("conflict cert");
        verify_quorum_certificate(&certificate, &key_map, 3).expect("verify conflict cert");
        all_votes.extend(votes);
    }
    let equivocation = detect_equivocation(&all_votes);
    assert_eq!(equivocation.len(), 3, "all three TCP signers double-signed");
    for signer in ["a", "b", "c"] {
        assert!(equivocation.get(&(7, signer.to_string())).is_some_and(|values| values.len() == 2));
    }
    for handle in handles {
        handle.join().expect("acceptor join");
    }
}
