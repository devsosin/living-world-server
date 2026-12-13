//! 이동 서술 문장 (D-013): 서버 템플릿, 해라체 과거형. 계기마다 변형이 3개 이상이다.
//! 문장에는 서버가 아는 사실(지형·시간대·장소 이름·지각 단계가 허용한 정보)만 쓴다 —
//! 날씨·소리·냄새처럼 서버에 없는 정보와 정확한 좌표는 말하지 않는다.

use living_world_domain::map::{Bearing, Terrain};
use living_world_rules::perception::DayPhase;

use super::josa::{attach, eul_reul, i_ga, wa_gwa};

/// 지형마다·계기마다 준비한 변형 수 (3 이상).
pub(super) const VARIANTS: usize = 3;

/// 새 지형에 들어섰을 때.
pub(super) fn terrain_change(terrain: Terrain, variant: usize) -> &'static str {
    let lines: [&str; VARIANTS] = match terrain {
        Terrain::Forest => [
            "길 양옆으로 나무가 빽빽해지며 숲이 시작됐다.",
            "숲에 들어서자 시야가 나무줄기에 가로막혔다.",
            "뿌리가 얽힌 숲길로 접어들었다.",
        ],
        Terrain::Plain => [
            "시야가 트이고 길이 평평해졌다.",
            "걸음이 한결 가벼운 평지에 들어섰다.",
            "탁 트인 평지가 이어졌다.",
        ],
        Terrain::Hills => [
            "길이 완만한 오르막으로 바뀌었다.",
            "구릉이 물결치는 지대에 들어섰다.",
            "오르내리는 언덕길이 시작됐다.",
        ],
        Terrain::Mountains => [
            "길이 가팔라지고 바위가 많아졌다.",
            "산자락에 들어서 걸음이 무거워졌다.",
            "발밑이 돌투성이 산길로 바뀌었다.",
        ],
        Terrain::Swamp => [
            "발밑이 질척해지며 늪지가 시작됐다.",
            "늪에 들어서 걸음마다 진흙이 달라붙었다.",
            "물기 머금은 땅이 이어져 걸음이 더뎌졌다.",
        ],
        Terrain::Water => [
            "눈앞에 물길이 가로놓였다.",
            "길이 물가와 맞닿았다.",
            "물가를 따라 걷게 됐다.",
        ],
    };
    lines[variant % VARIANTS]
}

/// 시간대가 바뀌었을 때 (지각 반경이 달라지는 경계다).
pub(super) fn time_of_day(phase: DayPhase, variant: usize) -> &'static str {
    let lines: [&str; VARIANTS] = match phase {
        DayPhase::Dawn => [
            "동이 트기 시작했다.",
            "하늘 가장자리가 희붐하게 밝아 왔다.",
            "새벽빛이 번지며 어둠이 걷히기 시작했다.",
        ],
        DayPhase::Day => [
            "해가 높이 올라 사방이 환해졌다.",
            "아침이 완연해져 시야가 활짝 열렸다.",
            "날이 밝아 멀리까지 내다보였다.",
        ],
        DayPhase::Dusk => [
            "해가 기울며 길 위로 그림자가 길어졌다.",
            "해 질 무렵이 되어 사방이 붉게 물들었다.",
            "날이 저물기 시작했다.",
        ],
        DayPhase::Night => [
            "어둠이 내려 시야가 좁아졌다.",
            "해가 완전히 져서 앞이 잘 보이지 않았다.",
            "밤이 깊어 발끝 너머는 어두웠다.",
        ],
    };
    lines[variant % VARIANTS]
}

/// 장소 가까이를 지날 때. `place` 는 장소 이름이다.
pub(super) fn landmark_passed(place: &str, bearing: Bearing, variant: usize) -> String {
    let dir = bearing.korean();
    match variant % VARIANTS {
        0 => format!("{dir}쪽으로 {} 보였다.", attach(place, i_ga)),
        1 => format!("{} 옆에 두고 지나갔다.", attach(place, eul_reul)),
        _ => format!("{dir}쪽 멀리 {} 눈에 들어왔다.", attach(place, i_ga)),
    }
}

/// 진행 방향 앞쪽에서 몬스터 흔적(`sign`: "발자국" 등)이 보일 때. 방위만 말한다.
pub(super) fn sign_ahead(sign: &str, bearing: Bearing, variant: usize) -> String {
    let dir = bearing.korean();
    match variant % VARIANTS {
        0 => format!("{dir}쪽 앞길에서 {} 발견했다.", attach(sign, eul_reul)),
        1 => format!(
            "앞쪽 {dir}편에 {} 보였다. 걸음을 늦췄다.",
            attach(sign, i_ga)
        ),
        _ => format!(
            "{dir}쪽 앞에 {} 보여 조심해서 나아갔다.",
            attach(sign, i_ga)
        ),
    }
}

/// 중립·우호 개체를 가까이서 만났을 때 (전투 없는 만남). `label` 은 가까움 단계에서 보이는 이름이다.
pub(super) fn traveller_meeting(label: &str, bearing: Bearing, variant: usize) -> String {
    let dir = bearing.korean();
    match variant % VARIANTS {
        0 => format!(
            "{dir}쪽 길가에서 {} 만났다. 가볍게 인사를 나눴다.",
            attach(label, eul_reul)
        ),
        1 => format!(
            "{} 마주쳤다. 서로 길을 비켜 지나갔다.",
            attach(label, wa_gwa)
        ),
        _ => format!("{dir}쪽 길에서 {} 스쳐 지나갔다.", attach(label, eul_reul)),
    }
}

/// 진행 알림. `half` 는 절반을 넘었을 때, 아니면 남은 길이 약 1/4 일 때. `km` 는 반올림한 남은 거리.
pub(super) fn progress(half: bool, km: &str, variant: usize) -> String {
    let lines: [String; VARIANTS] = if half {
        [
            format!("절반쯤 왔다. 남은 길은 약 {km}km 였다."),
            format!("여정의 절반을 넘겼다. 앞으로 약 {km}km 가 남았다."),
            format!("반쯤 걸었다. 목적지까지 약 {km}km 가 남았다."),
        ]
    } else {
        [
            format!("목적지가 가까워졌다. 남은 길은 약 {km}km 였다."),
            format!("거의 다 왔다. 앞으로 약 {km}km 만 더 가면 됐다."),
            format!("끝이 보이기 시작했다. 약 {km}km 가 남았다."),
        ]
    };
    lines[variant % VARIANTS].clone()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const WORDS: [&str; 6] = [
        "늑대 무리",
        "무너진 망루",
        "붉은엄니 야영지",
        "발자국",
        "상단",
        "연기",
    ];

    #[test]
    fn every_trigger_has_at_least_three_distinct_variants() {
        for terrain in Terrain::ALL {
            let set: HashSet<_> = (0..VARIANTS).map(|v| terrain_change(terrain, v)).collect();
            assert_eq!(set.len(), VARIANTS, "{terrain:?}");
        }
        for phase in [
            DayPhase::Dawn,
            DayPhase::Day,
            DayPhase::Dusk,
            DayPhase::Night,
        ] {
            let set: HashSet<_> = (0..VARIANTS).map(|v| time_of_day(phase, v)).collect();
            assert_eq!(set.len(), VARIANTS);
        }
        for word in WORDS {
            let texts =
                |f: &dyn Fn(usize) -> String| (0..VARIANTS).map(f).collect::<HashSet<_>>().len();
            assert_eq!(texts(&|v| landmark_passed(word, Bearing::Ne, v)), VARIANTS);
            assert_eq!(texts(&|v| sign_ahead(word, Bearing::Ne, v)), VARIANTS);
            assert_eq!(
                texts(&|v| traveller_meeting(word, Bearing::Ne, v)),
                VARIANTS
            );
        }
        assert_eq!(
            (0..VARIANTS)
                .map(|v| progress(true, "4", v))
                .collect::<HashSet<_>>()
                .len(),
            VARIANTS
        );
        assert_eq!(
            (0..VARIANTS)
                .map(|v| progress(false, "1.5", v))
                .collect::<HashSet<_>>()
                .len(),
            VARIANTS
        );
    }

    #[test]
    fn particles_follow_the_final_consonant() {
        assert_eq!(
            landmark_passed("무너진 망루", Bearing::Nw, 0),
            "북서쪽으로 무너진 망루가 보였다."
        );
        assert_eq!(
            landmark_passed("붉은엄니 야영지", Bearing::E, 1),
            "붉은엄니 야영지를 옆에 두고 지나갔다."
        );
        assert_eq!(
            sign_ahead("발자국", Bearing::N, 0),
            "북쪽 앞길에서 발자국을 발견했다."
        );
        assert_eq!(
            sign_ahead("연기", Bearing::N, 1),
            "앞쪽 북편에 연기가 보였다. 걸음을 늦췄다."
        );
        assert_eq!(
            traveller_meeting("상단", Bearing::S, 1),
            "상단과 마주쳤다. 서로 길을 비켜 지나갔다."
        );
        assert_eq!(
            traveller_meeting("여행자", Bearing::S, 1),
            "여행자와 마주쳤다. 서로 길을 비켜 지나갔다."
        );
    }

    #[test]
    fn sentences_are_past_tense_plain_style_without_ungrounded_words() {
        // 날씨·소리·냄새는 서버 상태에 없다.
        const BANNED: [&str; 8] = [
            "비가", "바람", "안개", "눈이", "소리", "냄새", "구름", "새가",
        ];
        let mut all: Vec<String> = Vec::new();
        for v in 0..VARIANTS {
            for terrain in Terrain::ALL {
                all.push(terrain_change(terrain, v).to_owned());
            }
            for phase in [
                DayPhase::Dawn,
                DayPhase::Day,
                DayPhase::Dusk,
                DayPhase::Night,
            ] {
                all.push(time_of_day(phase, v).to_owned());
            }
            all.push(landmark_passed("망루", Bearing::N, v));
            all.push(sign_ahead("발자국", Bearing::N, v));
            all.push(traveller_meeting("행상", Bearing::N, v));
            all.push(progress(true, "4", v));
            all.push(progress(false, "1", v));
        }
        for text in all {
            assert!(text.ends_with("다."), "{text}");
            assert!(
                !text.ends_with("한다.") && !text.ends_with("본다."),
                "{text}"
            );
            for word in BANNED {
                assert!(!text.contains(word), "{word} in {text}");
            }
        }
    }
}
