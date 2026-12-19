//! 요청을 보낸 주소: 시도 제한의 키. 기본은 TCP 상대 주소이고, 앞단 프록시(nginx)가 `X-Forwarded-For` 를 붙이는 배치에서만
//! 설정으로 그 헤더를 믿는다 (켜면 **프록시가 덧붙인 맨 오른쪽 값**을 쓴다: 왼쪽은 클라이언트가 꾸밀 수 있다).

use std::net::{IpAddr, SocketAddr};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;

use crate::app::AppState;
use crate::world::WorldError;

const FORWARDED_FOR: &str = "x-forwarded-for";

/// 주소를 어디서 읽는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClientIpSource {
    /// TCP 상대 주소 (기본).
    #[default]
    Peer,
    /// 앞단 프록시가 덧붙인 `X-Forwarded-For` 의 맨 오른쪽 값. 프록시 없이 켜면 누구나 주소를 꾸밀 수 있다.
    ForwardedFor,
}

/// 요청자 주소. 알 수 없으면(소켓 없이 부른 시험) 미지정 주소 하나로 모아 센다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientIp(pub IpAddr);

impl ClientIp {
    fn resolve(source: ClientIpSource, peer: Option<SocketAddr>, headers: &HeaderMap) -> ClientIp {
        let forwarded = || {
            headers
                .get(FORWARDED_FOR)?
                .to_str()
                .ok()?
                .rsplit(',')
                .next()?
                .trim()
                .parse()
                .ok()
        };
        let ip = match source {
            ClientIpSource::ForwardedFor => forwarded(),
            ClientIpSource::Peer => None,
        }
        .or_else(|| peer.map(|addr| addr.ip()))
        .unwrap_or(IpAddr::from([0, 0, 0, 0]));
        ClientIp(ip)
    }
}

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = WorldError;

    async fn from_request_parts(parts: &mut Parts, app: &AppState) -> Result<ClientIp, WorldError> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(addr)| *addr);
        Ok(ClientIp::resolve(
            app.accounts().client_ip_source(),
            peer,
            &parts.headers,
        ))
    }
}

#[cfg(test)]
mod tests;
