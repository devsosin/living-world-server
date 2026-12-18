//! `/catalog/*`: 아이템 카탈로그 번들과 인덱스를 정적 경로로 낸다 (design/30). CDN 은 이 앞의 캐시일 뿐이다.

mod bundle;
mod handler;

pub use bundle::ItemBundle;
pub use handler::router;
