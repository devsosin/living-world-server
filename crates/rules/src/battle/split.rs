//! 공동 전투의 보상 분배 (D-189 C): 누가 보상을 받는가(참가 조건)와 경험치를 나눌 때 세는 인원.
//! 경험치 몫은 기존 균등 분할·파티 규모 배수(D-053·D-055, `growth::party_xp_share`)를 그대로 쓰고, 여기서는 참가 조건만 정한다.
//! 참가 조건을 채우지 못한 멤버의 몫은 남에게 가지 않고 사라진다. 골드·드롭은 참가자 각자 따로 굴리고, 포획은 시도한 사람 몫이다.

use super::state::Combatant;

/// 전투 시간 중 이 비율(%) 이상 접속해 있어야 참가로 본다.
pub const PARTICIPATION_PERCENT: u32 = 20;

/// 한 멤버의 전투 기록: 참가 조건과 기여도 표시의 입력.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberRecord {
    pub member: u64,
    /// 직접 조종한(자동 조종이 아닌) 틱 수.
    pub connected_ticks: u32,
    /// 캐릭터와 그가 부리는 유닛이 준 피해 합.
    pub damage_dealt: u32,
    /// 캐릭터와 그가 부리는 유닛이 받은 피해 합.
    pub damage_taken: u32,
    /// 캐릭터가 적중시킨 횟수(공격·피해 스킬)와 받은 공격 횟수.
    pub hits: u32,
    /// 캐릭터가 효과 있게 쓴 스킬 횟수 (치유 포함).
    pub skill_uses: u32,
}

impl MemberRecord {
    /// 플레이어 캐릭터 유닛 `player` 와 그가 부리는 유닛들 `owned` 의 기록으로 만든다.
    pub fn of<'a>(
        member: u64,
        connected_ticks: u32,
        player: &Combatant,
        owned: impl Iterator<Item = &'a Combatant>,
    ) -> MemberRecord {
        let (mut dealt, mut taken) = (player.damage_dealt, player.damage_taken);
        for unit in owned {
            dealt += unit.damage_dealt;
            taken += unit.damage_taken;
        }
        let counters = &player.counters;
        MemberRecord {
            member,
            connected_ticks,
            damage_dealt: dealt,
            damage_taken: taken,
            hits: counters.attack_hits + counters.skill_hits + counters.hits_taken,
            skill_uses: counters.uses.iter().sum(),
        }
    }

    /// 피해·치유·피격 중 하나라도 기록이 있는가.
    pub fn active(&self) -> bool {
        self.damage_dealt > 0 || self.damage_taken > 0 || self.hits > 0 || self.skill_uses > 0
    }

    /// 참가 조건: 전투 시간(`battle_ticks`)의 20% 이상 접속해 있고 기록이 있다.
    pub fn participated(&self, battle_ticks: u32) -> bool {
        u64::from(self.connected_ticks) * 100
            >= u64::from(battle_ticks) * u64::from(PARTICIPATION_PERCENT)
            && self.active()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(connected_ticks: u32, damage_dealt: u32) -> MemberRecord {
        MemberRecord {
            member: 1,
            connected_ticks,
            damage_dealt,
            damage_taken: 0,
            hits: 0,
            skill_uses: 0,
        }
    }

    #[test]
    fn twenty_percent_of_the_battle_connected_is_the_boundary() {
        assert!(record(20, 1).participated(100));
        assert!(!record(19, 1).participated(100));
        assert!(record(0, 1).participated(0), "틱이 없는 전투는 조건이 없다");
    }

    #[test]
    fn a_member_with_no_record_does_not_take_part_however_long_they_stayed() {
        assert!(!record(100, 0).participated(100));
        let hit = MemberRecord {
            hits: 1,
            ..record(100, 0)
        };
        assert!(hit.participated(100));
        let healer = MemberRecord {
            skill_uses: 1,
            ..record(100, 0)
        };
        assert!(healer.participated(100));
        let hurt = MemberRecord {
            damage_taken: 5,
            ..record(100, 0)
        };
        assert!(hurt.participated(100));
    }
}
