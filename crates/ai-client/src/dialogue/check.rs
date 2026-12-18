//! 대사 줄의 서버 쪽 검사 (SRV-499 후속): 말수 적은 NPC 의 문장 수 상한과, 말해도 되는 것 밖의 장소 언급 거르기.
//! 둘 다 싸고 결정적이라 AI 응답을 받을 때마다 줄마다 돌린다. 걸린 줄은 자르거나(문장 수) 버려서(장소) 템플릿 대사가 남게 한다.

/// 말수가 많지 않은 NPC 의 대사 한 줄 문장 수 상한 (design/07: 기본은 한두 문장).
pub const MAX_QUIET_SENTENCES: usize = 2;

/// 문장 끝 글자.
const SENTENCE_ENDS: [char; 4] = ['.', '!', '?', '…'];

/// 문장 끝을 따라붙는 닫는 따옴표·괄호.
const CLOSERS: [char; 6] = ['"', '\'', '”', '’', ')', '」'];

/// `line` 을 앞에서 `max` 문장까지만 남긴다. 문장 끝은 `.!?…` 뒤에 공백이나 글의 끝이 오는 곳이라 `3.5` 같은 소수는 끊지 않는다.
/// 이미 `max` 문장 이하이면 그대로 돌려준다 (빌리기만 한다).
pub fn limit_sentences(line: &str, max: usize) -> &str {
    let mut count = 0;
    let mut chars = line.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if !SENTENCE_ENDS.contains(&ch) {
            continue;
        }
        let mut end = at + ch.len_utf8();
        // 연달아 오는 끝 글자·닫는 따옴표는 같은 문장에 붙인다 ("…!", `."`).
        while let Some(&(next_at, next)) = chars.peek() {
            if !SENTENCE_ENDS.contains(&next) && !CLOSERS.contains(&next) {
                break;
            }
            end = next_at + next.len_utf8();
            chars.next();
        }
        if chars.peek().is_some_and(|(_, next)| !next.is_whitespace()) {
            continue;
        }
        count += 1;
        if count == max {
            return line[..end].trim_end();
        }
    }
    line
}

/// `line` 이 `allowed`(말해도 되는 글) 에 없는 알려진 장소 이름을 말하는가. `places` 는 월드에 있는 장소 이름들이다.
pub fn mentions_unknown_place(line: &str, allowed: &str, places: &[String]) -> bool {
    places
        .iter()
        .any(|place| line.contains(place.as_str()) && !allowed.contains(place.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_sentences_are_cut_after_the_limit() {
        let line = "성문은 내가 지킨다. 수상한 짓만 안 하면 조용히 지나가라! 밤엔 나서지 마라.";
        assert_eq!(
            limit_sentences(line, 2),
            "성문은 내가 지킨다. 수상한 짓만 안 하면 조용히 지나가라!"
        );
        assert_eq!(limit_sentences(line, 1), "성문은 내가 지킨다.");
        assert_eq!(limit_sentences("한 문장뿐이다.", 2), "한 문장뿐이다.");
        assert_eq!(limit_sentences("끝 글자가 없다", 2), "끝 글자가 없다");
    }

    #[test]
    fn decimals_and_trailing_marks_do_not_split_a_sentence() {
        assert_eq!(
            limit_sentences("값은 3.5골드다. 알겠나?! 그럼 가라.", 2),
            "값은 3.5골드다. 알겠나?!"
        );
        assert_eq!(
            limit_sentences("\"가라.\" 그리고 오지 마라. 끝이다.", 2),
            "\"가라.\" 그리고 오지 마라."
        );
    }

    #[test]
    fn a_place_outside_the_allowed_text_is_flagged_and_one_inside_is_not() {
        let places = vec!["붉은엄니".to_owned(), "동쪽 협곡".to_owned()];
        let allowed = "동쪽 협곡 너머에 터를 잡았다";
        assert!(mentions_unknown_place("붉은엄니가 온다.", allowed, &places));
        assert!(!mentions_unknown_place(
            "동쪽 협곡이 어수선하다.",
            allowed,
            &places
        ));
        assert!(!mentions_unknown_place("조용하다.", allowed, &places));
        assert!(!mentions_unknown_place("붉은엄니가 온다.", allowed, &[]));
    }
}
