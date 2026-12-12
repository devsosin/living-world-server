//! 오류 응답과 코드.

mod api_error;
mod army;
mod code;
mod movement;
mod path;

pub use api_error::ApiError;
pub use code::ErrorCode;

#[cfg(test)]
mod tests;
