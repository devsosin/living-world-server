use axum::http::HeaderValue;

use super::*;

fn headers(value: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(FORWARDED_FOR, HeaderValue::from_str(value).unwrap());
    headers
}

fn peer() -> Option<SocketAddr> {
    Some("10.1.1.1:5000".parse().unwrap())
}

#[test]
fn peer_mode_ignores_the_forwarded_header() {
    let ip = ClientIp::resolve(ClientIpSource::Peer, peer(), &headers("6.6.6.6"));
    assert_eq!(ip.0, IpAddr::from([10, 1, 1, 1]));
}

#[test]
fn forwarded_mode_takes_the_rightmost_entry_the_proxy_appended() {
    let ip = ClientIp::resolve(
        ClientIpSource::ForwardedFor,
        peer(),
        &headers("6.6.6.6, 203.0.113.7"),
    );
    assert_eq!(ip.0, IpAddr::from([203, 0, 113, 7]));
}

#[test]
fn falls_back_to_the_peer_then_to_an_unspecified_address() {
    let bad = ClientIp::resolve(ClientIpSource::ForwardedFor, peer(), &headers("nonsense"));
    assert_eq!(bad.0, IpAddr::from([10, 1, 1, 1]));
    let none = ClientIp::resolve(ClientIpSource::Peer, None, &HeaderMap::new());
    assert_eq!(none.0, IpAddr::from([0, 0, 0, 0]));
}
