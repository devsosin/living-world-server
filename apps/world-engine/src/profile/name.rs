//! 캐릭터 이름 규칙: 공백을 다듬은 뒤 1~16자, 제어 문자 없음. 중복은 월드가 본다 (`WorldState::enroll`).

/// 이름 최대 글자 수.
pub const NAME_MAX_CHARS: usize = 16;

/// 앞뒤 공백을 다듬은 이름. 규칙에 맞지 않으면 `None`.
pub fn clean(raw: &str) -> Option<&str> {
    let name = raw.trim();
    let chars = name.chars().count();
    let ok = (1..=NAME_MAX_CHARS).contains(&chars) && !name.chars().any(char::is_control);
    ok.then_some(name)
}

#[cfg(test)]
mod tests;
