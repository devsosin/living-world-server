//! `rules::battle` 타입 → wire 타입 변환. 단방향이며 I/O 가 없다.
//! 책임별로 나눴다: 식별자, 프레임·이벤트, 시작·스냅샷, 종료·포획 결과.

mod candidate;
mod delta;
mod end;
mod frame;
mod ids;
mod start;
