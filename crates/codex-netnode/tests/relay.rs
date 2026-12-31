//! T187 (ORD-183, item 1): the iroh relayed/discovered path exercised offline with a local
//! relay server (`iroh::test_utils::run_relay_server`, no internet): a relay-only endpoint pair
//! (no direct IP transports; the ticket carries the relay address only) exchanges a session over
//! the relayed path; with loopback direct transports plus the relay, the direct path is
//! preferred; a dead ticket fails with E_UNAVAILABLE / E_TIMEOUT and never hangs.

use std::io::{Read, Write};
use std::sync::Arc;
use std::time::{Duration, Instant};

use codex_netnode::identity::NodeKey;
use codex_netnode::iroh_transport::IrohTransport;
use codex_netnode::transport::{Listener, Transport};

fn wait_selected(transport: &IrohTransport, want_relay: bool, within: Duration) -> Option<bool> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if let Some(relay) = transport.last_accepted_selected_is_relay()
            && relay == want_relay
        {
            return Some(relay);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    transport.last_accepted_selected_is_relay()
}

#[test]
fn a_session_flows_over_the_local_relay_and_the_direct_path_is_preferred_when_present() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("runtime");
    // the local relay server stands in for the n0 relay: no internet is used
    let (relay_map, _relay_url, _server) = rt.block_on(async {
        iroh::test_utils::run_relay_server()
            .await
            .expect("local relay server")
    });

    // ── 1. relay only: no direct IP transports, the ticket carries the relay address only ──
    let server_key = NodeKey::generate().expect("key");
    let client_key = NodeKey::generate().expect("key");
    let server =
        Arc::new(IrohTransport::bind_relay_only(&server_key, relay_map.clone()).expect("server"));
    let ticket = server.ticket().to_string();
    let body = ticket.strip_prefix("iroh:").expect("iroh ticket");
    assert!(
        body.contains("Relay"),
        "the relay address is in the ticket: {body}"
    );
    assert!(
        !body.contains("\"Ip\""),
        "a relay-only ticket carries no direct address: {body}"
    );
    let client = IrohTransport::bind_relay_only(&client_key, relay_map.clone()).expect("client");
    let accepting = Arc::clone(&server);
    let accept = std::thread::spawn(move || {
        // the dialer speaks first (the op protocol sends its HELLO first), so the accepted
        // connection surfaces a bi stream as soon as the first frame arrives
        let mut conn = accepting.accept().expect("accept over the relay");
        let mut request = [0u8; 4];
        conn.read_exact(&mut request).expect("read");
        assert_eq!(&request, b"ping");
        conn.write_all(b"relayed").expect("write");
    });
    let mut conn = client.dial(&ticket).expect("dial over the relay");
    conn.write_all(b"ping").expect("write");
    let mut buf = [0u8; 7];
    conn.read_exact(&mut buf).expect("read");
    assert_eq!(&buf, b"relayed");
    accept.join().expect("accept thread");
    let relayed = wait_selected(&server, true, Duration::from_secs(10));
    assert_eq!(
        relayed,
        Some(true),
        "the session went over the relayed path"
    );

    // ── 2. direct + relay: the direct loopback path is preferred when it works ──
    let server_key = NodeKey::generate().expect("key");
    let client_key = NodeKey::generate().expect("key");
    let server =
        Arc::new(IrohTransport::bind_with_relay(&server_key, relay_map.clone()).expect("server"));
    let ticket = server.ticket().to_string();
    let client = IrohTransport::bind_with_relay(&client_key, relay_map).expect("client");
    let accepting = Arc::clone(&server);
    let accept = std::thread::spawn(move || {
        let mut conn = accepting.accept().expect("accept direct");
        let mut request = [0u8; 4];
        conn.read_exact(&mut request).expect("read");
        conn.write_all(b"direct").expect("write");
    });
    let mut conn = client.dial(&ticket).expect("dial direct");
    conn.write_all(b"ping").expect("write");
    let mut buf = [0u8; 6];
    conn.read_exact(&mut buf).expect("read");
    assert_eq!(&buf, b"direct");
    accept.join().expect("accept thread");
    let direct = wait_selected(&server, false, Duration::from_secs(10));
    assert_eq!(
        direct,
        Some(false),
        "the direct path is selected when a direct address is present"
    );
    let _ = server;
    rt.shutdown_background();
}

#[test]
fn a_dead_or_bad_ticket_is_e_unavailable_or_e_timeout_and_never_hangs() {
    // keep the wait short in the test (no `unsafe` env mutation: the transport's own setter)
    codex_netnode::iroh_transport::set_dial_timeout_secs(3);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("runtime");
    // the local relay stays alive while the dead ticket is dialled
    let (relay_map, _relay_url, _server) = rt.block_on(async {
        iroh::test_utils::run_relay_server()
            .await
            .expect("local relay server")
    });
    let key = NodeKey::generate().expect("key");
    let client = IrohTransport::bind_relay_only(&key, relay_map.clone()).expect("client");

    // a ticket naming an endpoint id that was never bound (a valid ticket shape, a dead node):
    // the relay address is the local relay's, the endpoint id is a fresh key's
    let template_key = NodeKey::generate().expect("key");
    let template =
        IrohTransport::bind_relay_only(&template_key, relay_map).expect("template endpoint");
    let template_ticket = template.ticket().to_string();
    let unknown_key = NodeKey::generate().expect("key");
    let unknown_hex: String = unknown_key
        .public()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut parsed: serde_json::Value =
        serde_json::from_str(template_ticket.strip_prefix("iroh:").expect("iroh")).expect("json");
    parsed["endpoint"]["id"] = serde_json::Value::String(unknown_hex);
    let dead_ticket = format!("iroh:{}", serde_json::to_string(&parsed).expect("json"));
    let started = Instant::now();
    let error = match client.dial(&dead_ticket) {
        Ok(_) => panic!("a dead ticket must not connect"),
        Err(error) => error.to_string(),
    };
    assert!(
        error.contains("E_UNAVAILABLE") || error.contains("E_TIMEOUT"),
        "a dead ticket is a typed failure: {error}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "the dial did not hang: {:?}",
        started.elapsed()
    );

    // a ticket that is not even a ticket
    let error = match client.dial("iroh:{not json") {
        Ok(_) => panic!("a bad ticket must not connect"),
        Err(error) => error.to_string(),
    };
    assert!(error.contains("iroh ticket"), "{error}");
    rt.shutdown_background();
}
