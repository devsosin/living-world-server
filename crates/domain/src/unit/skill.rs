//! 포획 몬스터 종별 고유 스킬 정의 (design/26, D-044 B). **정적 데이터**: 종마다 하나, 레벨만으로 해금된다.
//! 발동 조건·쿨다운·효과 수치는 전투 규칙(`rules::battle`)이 가진다.

/// 몬스터 스킬 해금 레벨 (가설).
const UNLOCK_LEVEL: u32 = 3;

/// 종별 고유 스킬표.
pub const UNIT_SKILLS: [UnitSkillDef; 2] = [
    UnitSkillDef {
        id: "pack_hunt",
        species: "wolf",
        name: "무리 사냥",
        active: true,
        unlock_level: UNLOCK_LEVEL,
        description: "아군과 함께 둘러싼 표적을 공격력 ×1.4 로 문다. 쿨다운 50틱.",
    },
    UnitSkillDef {
        id: "charge",
        species: "forest_boar",
        name: "돌진",
        active: true,
        unlock_level: UNLOCK_LEVEL,
        description: "사거리 4 안의 적에게 두 배 속도로 달려 첫 타 ×1.5. 쿨다운 75틱.",
    },
];

/// 종별 고유 스킬 한 건.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitSkillDef {
    pub id: &'static str,
    /// 이 스킬을 가진 종의 ID.
    pub species: &'static str,
    pub name: &'static str,
    /// 쿨다운이 있는 자동 발동 액티브인가 (둘 다 `true`, 패시브는 아직 없다).
    pub active: bool,
    pub unlock_level: u32,
    pub description: &'static str,
}

/// 이 종의 고유 스킬 (없으면 `None`).
pub fn unit_skill_of(species: &str) -> Option<&'static UnitSkillDef> {
    UNIT_SKILLS.iter().find(|skill| skill.species == species)
}

/// 이 종이 레벨 `level` 까지 해금하는 스킬 ID (해금 레벨 순서).
pub fn unlocked_skill_ids(species: &str, level: u32) -> Vec<&'static str> {
    UNIT_SKILLS
        .iter()
        .filter(|skill| skill.species == species && skill.unlock_level <= level)
        .map(|skill| skill.id)
        .collect()
}
