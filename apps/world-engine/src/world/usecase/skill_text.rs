//! 스킬 서술의 서버 템플릿 (AI 서술이 아니다): 발견 문장, 설명, 숙련·무기 숙련 알림.
//! 발견 문장은 조건을 직접 말하지 않고 "깨달음"만 알린다 (D-035).

use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_protocol::SkillKind;

use super::josa::{attach, i_ga};

/// 스킬 발견 문장.
pub(super) fn discovered(skill: &SkillId) -> String {
    match skill.0.as_str() {
        "guard" => "위기를 넘기고 나니 몸을 지키는 법이 손에 익었다. 방어의 감을 얻었다.",
        "power_strike" => {
            "검을 거듭 휘두르다 보니 힘을 한곳에 싣는 법을 알게 됐다. 강타의 감을 얻었다."
        }
        "fireball" => "지팡이를 쥔 손끝에 마력이 모이는 것을 느꼈다. 화염구의 감을 얻었다.",
        "aimed_shot" => {
            "활시위를 거듭 당기다 보니 겨누는 법이 몸에 배었다. 조준 사격의 감을 얻었다."
        }
        "iron_skin" => "수없이 맞아 보니 몸이 단단해졌다. 강건의 감을 얻었다.",
        "scouting" => "흔적을 살피다 보니 발자국의 방향이 읽히기 시작했다. 정찰의 감을 얻었다.",
        "tracking" => "이어진 흔적의 끝에 닿으며 쫓는 눈이 트였다. 추적의 감을 얻었다.",
        "taming" => {
            "맞서는 짐승을 달래 보려 하며 마음을 읽는 법을 어렴풋이 깨달았다. 조련의 감을 얻었다."
        }
        "field_medicine" => {
            "크게 다친 몸을 쉬게 하며 상처를 돌보는 법을 익혔다. 응급처치의 감을 얻었다."
        }
        "leadership" => "함께 싸운 이들을 이끄는 법을 알게 됐다. 통솔의 감을 얻었다.",
        "trade_sense" => "거래를 거듭하며 값의 흐름이 보이기 시작했다. 거래감을 얻었다.",
        "haggling" => "상인의 길에 들어서자 흥정의 요령이 따라왔다. 흥정을 얻었다.",
        _ => "새로운 감각을 깨달았다.",
    }
    .to_owned()
}

/// 적이 쓴 스킬을 목격했을 때의 문장 (익힌 것이 아니다, D-068).
pub(super) fn seen(skill: &SkillId) -> String {
    match skill.0.as_str() {
        "guard" => "적이 몸을 굳히고 공격을 받아내는 것을 보았다. 방어라는 기술이다.",
        "power_strike" => "적이 온 힘을 실어 내리치는 것을 보았다. 강타라는 기술이다.",
        "fireball" => "적이 손끝에서 불덩이를 쏘아 내는 것을 보았다. 화염구라는 기술이다.",
        "aimed_shot" => "적이 멀리서 겨누어 쏘는 것을 보았다. 조준 사격이라는 기술이다.",
        _ => "처음 보는 기술을 보았다.",
    }
    .to_owned()
}

/// 본 적만 있던 스킬을 익혔을 때의 문장 (조건을 말하지 않는다).
pub(super) fn learned(skill: &SkillId) -> String {
    let name = match skill.0.as_str() {
        "guard" => "방어",
        "power_strike" => "강타",
        "fireball" => "화염구",
        "aimed_shot" => "조준 사격",
        _ => return "문득 그 기술의 이치가 몸에 와닿았다.".to_owned(),
    };
    format!("그 기술의 이치가 문득 몸에 와닿았다. {name}을(를) 익혔다.")
}

/// 스킬 설명 (발견 뒤에만 스냅샷에 실린다).
pub(super) fn description(skill: &SkillId) -> String {
    match skill.0.as_str() {
        "guard" => "잠시 방어를 굳혀 받는 피해를 줄인다.",
        "power_strike" => "가까운 적에게 힘을 실은 일격을 가한다.",
        "fireball" => "먼 적에게 화염구를 날린다.",
        "aimed_shot" => "먼 적을 겨누어 쏜다.",
        "iron_skin" => "맞은 경험이 몸을 단단하게 한다.",
        "scouting" => "주변의 흔적과 움직임을 더 멀리서 알아챈다.",
        "tracking" => "이어진 흔적을 더 쉽게 따라간다.",
        "taming" => "맞선 짐승을 길들일 확률을 높인다.",
        "field_medicine" => "쉴 때 상처를 더 잘 돌본다.",
        "leadership" => "함께 싸우는 부대의 사기를 북돋운다.",
        "trade_sense" => "거래에서 값을 읽는 눈이다.",
        "haggling" => "상점에서 더 유리하게 값을 흥정한다.",
        _ => "",
    }
    .to_owned()
}

/// 표시용 분류: 도메인 정의는 능동·수동만 알아서 탐험·보조는 ID 로 가른다.
pub(super) fn passive_kind(skill: &SkillId) -> SkillKind {
    match skill.0.as_str() {
        "scouting" | "tracking" => SkillKind::Exploration,
        "taming" | "field_medicine" | "leadership" | "trade_sense" | "haggling" => {
            SkillKind::Support
        }
        _ => SkillKind::Passive,
    }
}

/// 숙련 단계가 오른 알림. 다음 단계가 무엇을 여는지는 알리지 않는다 (D-037).
pub(super) fn mastery_up(skill: &SkillId, level: u32) -> String {
    format!(
        "{} 더 익숙해졌다. (숙련 {level})",
        attach(&name(skill), i_ga)
    )
}

/// 무기 숙련 단계가 오른 알림.
pub(super) fn weapon_up(weapon: WeaponType, level: u32) -> String {
    let family = match weapon {
        WeaponType::Sword => "검",
        WeaponType::Staff => "지팡이",
        WeaponType::Dagger => "단검",
        WeaponType::Bow => "활",
    };
    format!("{family} 숙련이 올랐다. ({level}단계)")
}

fn name(skill: &SkillId) -> String {
    match skill.0.as_str() {
        "guard" => "방어",
        "power_strike" => "강타",
        "fireball" => "화염구",
        "aimed_shot" => "조준 사격",
        "iron_skin" => "강건",
        "scouting" => "정찰",
        "tracking" => "추적",
        "taming" => "조련",
        "field_medicine" => "응급처치",
        "leadership" => "통솔",
        "trade_sense" => "거래감",
        "haggling" => "흥정",
        _ => "기술",
    }
    .to_owned()
}

/// 단련(걷기·맷집) 단계가 올랐다는 서술.
pub(super) fn passive_up(passive: &str, level: u32) -> String {
    let name = match passive {
        "walking" => "걷기",
        "toughness" => "맷집",
        other => other,
    };
    format!("{name} 단련이 올랐다. ({level}단계)")
}
