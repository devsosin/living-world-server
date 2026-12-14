//! 한국어 조사 선택: 앞말의 마지막 글자 받침으로 조사 형태를 고른다.

const HANGUL_START: u32 = 0xAC00;
const HANGUL_END: u32 = 0xD7A3;
/// 종성 하나 = 한 음절 안 28칸 중 인덱스, 0 이 받침 없음.
const FINAL_COUNT: u32 = 28;
const RIEUL_FINAL: u32 = 8;

/// 받침 종류. 한글이 아닌 끝 글자는 숫자·영문이어도 받침 없음으로 본다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Batchim {
    None,
    /// ㄹ 받침 (`(으)로` 가 "로" 를 고른다).
    Rieul,
    Other,
}

/// 을/를
pub(in crate::world) fn eul_reul(word: &str) -> &'static str {
    pick(word, "를", "을")
}

/// 이/가
pub(in crate::world) fn i_ga(word: &str) -> &'static str {
    pick(word, "가", "이")
}

/// 와/과
pub(in crate::world) fn wa_gwa(word: &str) -> &'static str {
    pick(word, "와", "과")
}

/// (으)로: 받침 없음·ㄹ 받침이면 "로", 그 외 "으로".
pub(in crate::world) fn euro(word: &str) -> &'static str {
    match batchim(word) {
        Batchim::None | Batchim::Rieul => "로",
        Batchim::Other => "으로",
    }
}

/// 앞말 + 조사 (공백 없이 붙인 문자열).
pub(in crate::world) fn attach(word: &str, josa: fn(&str) -> &'static str) -> String {
    format!("{word}{}", josa(word))
}

fn pick(word: &str, open: &'static str, closed: &'static str) -> &'static str {
    match batchim(word) {
        Batchim::None => open,
        Batchim::Rieul | Batchim::Other => closed,
    }
}

fn batchim(word: &str) -> Batchim {
    let Some(last) = word.trim_end().chars().last() else {
        return Batchim::None;
    };
    let code = u32::from(last);
    if !(HANGUL_START..=HANGUL_END).contains(&code) {
        return Batchim::None;
    }
    match (code - HANGUL_START) % FINAL_COUNT {
        0 => Batchim::None,
        RIEUL_FINAL => Batchim::Rieul,
        _ => Batchim::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_particle_follows_the_final_consonant() {
        assert_eq!(attach("늑대", eul_reul), "늑대를");
        assert_eq!(attach("오크", eul_reul), "오크를");
        assert_eq!(attach("고블린", eul_reul), "고블린을");
        assert_eq!(attach("곰", eul_reul), "곰을");
    }

    #[test]
    fn subject_particle() {
        assert_eq!(i_ga("늑대"), "가");
        assert_eq!(i_ga("고블린"), "이");
    }

    #[test]
    fn with_particle() {
        assert_eq!(attach("고블린", wa_gwa), "고블린과");
        assert_eq!(attach("늑대", wa_gwa), "늑대와");
    }

    #[test]
    fn euro_takes_ro_after_no_final_or_rieul() {
        assert_eq!(euro("성문"), "으로");
        assert_eq!(euro("숲"), "으로");
        assert_eq!(euro("마을"), "로");
        assert_eq!(euro("늑대"), "로");
    }

    #[test]
    fn non_hangul_ends_count_as_open_and_empty_is_safe() {
        assert_eq!(eul_reul("슬라임2"), "를");
        assert_eq!(eul_reul("Orc"), "를");
        assert_eq!(euro("3"), "로");
        assert_eq!(eul_reul(""), "를");
    }
}
