//! T187 (ORD-183): the libp2p traversal components are composed into the swarm and a non-local
//! multiaddr is accepted (the transport no longer restricts dials to loopback).

use std::io::{Read, Write};

use codex_netnode::identity::NodeKey;
use codex_netnode::libp2p_transport::{Libp2pTransport, parse_ticket, traversal_components};
use codex_netnode::transport::{Listener, Transport};

#[test]
fn the_libp2p_swarm_composes_the_traversal_components_and_accepts_non_local_addresses() {
    assert_eq!(
        traversal_components(),
        [
            "identify",
            "autonat",
            "circuit-relay-v2",
            "dcutr",
            "rendezvous"
        ]
    );
    // a non-local multiaddr parses (it is accepted, not refused by the build)
    let lan = parse_ticket("libp2p:/ip4/192.168.1.20/tcp/4001")
        .expect("a non-local multiaddr is accepted");
    assert!(lan.to_string().starts_with("/ip4/192.168.1.20/"));
    let v6 = parse_ticket("/ip6/2001:db8::1/tcp/4001").expect("IPv6 accepted");
    assert!(v6.to_string().starts_with("/ip6/2001:db8::1/"));
    assert!(parse_ticket("libp2p:not-a-multiaddr").is_err());

    // bind with the LAN listener enabled: the swarm comes up with the composed behaviour and
    // the ticket still advertises the loopback address (same-host peers keep working)
    let key = NodeKey::generate().expect("key");
    let transport = Libp2pTransport::bind(&key, false).expect("bind LAN mode");
    let ticket = transport.ticket().to_string();
    assert!(ticket.starts_with("libp2p:/ip4/127.0.0.1/tcp/"), "{ticket}");
    assert!(ticket.contains("/p2p/"));

    // two local nodes still exchange a stream with the traversal behaviour composed in
    let other = NodeKey::generate().expect("key");
    let server = Libp2pTransport::bind(&other, true).expect("bind loopback");
    let server_ticket = server.ticket().to_string();
    let accept = std::thread::spawn(move || {
        let mut connection = server.accept().expect("accept");
        connection.write_all(b"ping").expect("write");
    });
    let mut connection = transport.dial(&server_ticket).expect("dial loopback");
    let mut buf = [0u8; 4];
    connection.read_exact(&mut buf).expect("read");
    assert_eq!(&buf, b"ping");
    accept.join().expect("accept thread");
}
