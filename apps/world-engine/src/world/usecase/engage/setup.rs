//! 전투 설정: 플레이어 캐릭터·준비된 부대 유닛·조우 상대를 참가자로 만들고 종료 훅을 붙인다.

use std::iter::once;

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::Character;
use living_world_domain::item::WeaponType;
use living_world_domain::map::{BattleTerrain, MapPoint};
use living_world_domain::monster::{MonsterSpecies, SPEED_PERCENT_BASE, Variant};
use living_world_domain::unit::{JOB_TIMIDITY_DEFAULT, Tactic, Unit, UnitKind, unit_job};
use living_world_protocol::Encounter;
use living_world_rules::army::{battle_ready, morale_stats};
use living_world_rules::attributes::combat_derived;
use living_world_rules::battle::{
    Ability, BattleId, BattleParticipant, BattleSetup, Bounty, Side, Temper, UnitCombat, UnitLook,
    line_attack_range, weapon_attack_range,
};
use living_world_rules::capture::TameProfile;
use living_world_rules::encounter::{DepthTier, battle_terrain, leader_stats, scaled_reward};
use living_world_rules::leadership::{apply_power, flee_scale, kind_of, power_bonus_permille};
use living_world_rules::loot::roll_drops;
use living_world_rules::movement::resting_point;
use living_world_rules::random::RandomSource;
use living_world_rules::variant::{TraitEffects, resolve_effects, scaled_xp, variant_stats};

use super::super::{
    dungeon, effective, encounter_lock, formation, leadership, outcome, party, skills, unit_combat,
    unit_skill_order,
};
use super::variants;
use crate::battle::StartBattle;
use crate::world::types::WorldState;

/// 난수 한 번으로 전투 시드를 만들 때의 비트 수 (`f64` 가슴 정밀도).
const SEED_BITS: u32 = 53;

/// 적 한 마리를 만드는 값.
struct FoeParams<'a> {
    species: &'a MonsterSpecies,
    tier: DepthTier,
    level: u32,
    leader: bool,
    /// 던전 보스 방의 보스인가: 처치 경험치가 보스 풀로 정산된다 (D-093).
    boss: bool,
    /// 포획할 수 있는가 (던전은 아니다).
    tameable: bool,
    /// 개체 변이 (보스는 없다).
    variant: Option<&'a Variant>,
}

/// 아군 한 사람의 몫: 플레이어 캐릭터와 출전 부대 유닛, 그리고 그 유닛들의 입력표. 활성 캐릭터의 상태에서 만든다.
struct AlliedPart {
    setup: BattleSetup,
    /// 출전한 부대 유닛 사기의 합과 수 (여러 사람의 평균 사기를 한 값으로 합칠 때 쓴다).
    morale: MoraleTally,
}

/// 사기 합계와 유닛 수.
#[derive(Clone, Copy, Default)]
struct MoraleTally {
    sum: u32,
    count: u32,
}

/// 조우를 전투 시작 요청으로 만든다. 조우가 없거나 이미 전투 중이면 `None` (잠금도 푼다).
/// 활성 캐릭터가 조우를 만난 쪽(첫 멤버)이고, 파티와 함께라면 같은 자리의 접속 중인 쉬는 파티원이 함께 나간다 (D-188).
pub(in crate::world::usecase) fn prepare(state: &mut WorldState) -> Option<StartBattle> {
    let request = build(state);
    if request.is_none() {
        state.engaging = false;
    }
    request
}

fn build(state: &mut WorldState) -> Option<StartBattle> {
    if state.battle.is_some() {
        return None;
    }
    let encounter = state.encounter.as_ref()?;
    state.catalog.species(&encounter.species)?;
    let roller = state.roster.active();
    let members = party::battle_members(state, roller);
    let battle = state.last_battle + 1;
    let ids: Vec<EntityId> = members.iter().copied().map(EntityId).collect();
    if encounter_lock::lock_contact(state, battle, &ids).is_err() {
        return None;
    }
    state.last_battle = battle;
    let seed = (state.rng.next_unit() * (1u64 << SEED_BITS) as f64) as u64;
    state.battle_seed = Some(seed);
    let Some(setup) = joint_setup(state, BattleId(battle), seed, &members) else {
        encounter_lock::release(state, battle);
        return None;
    };
    Some(
        StartBattle::new(setup)
            .members(members)
            .on_end(Box::new(outcome::apply)),
    )
}

/// 재시작으로 끊긴 전투의 설정을 저장된 ID·시드와 (전투 중 멈춰 있던) 월드 상태에서 다시 만든다.
/// 공동 전투였어도 조우를 만난 캐릭터 혼자의 전투로 다시 만든다 (다른 멤버는 상태 그대로 풀린다).
pub(in crate::world::usecase) fn rebuild(state: &WorldState) -> Option<BattleSetup> {
    solo_setup(state, BattleId(state.battle?.0), state.battle_seed?)
}

/// 플레이어 쪽 출전자(플레이어 + 출전 가능하고 HP 가 남은 부대 유닛)의 능력치. 조우 마릿수 계산이 쓴다.
pub(in crate::world::usecase) fn side_stats(state: &WorldState) -> Vec<Attributes> {
    let mut stats = vec![effective::stats(state)];
    stats.extend(ready_units(state).map(fighter_stats));
    stats
}

/// 출전하는 부대 유닛: 준비 상태이고 HP 가 남았고 사기가 20 이상이다 (design/24).
fn ready_units(state: &WorldState) -> impl Iterator<Item = &Unit> {
    state.army.units().iter().filter(|unit| battle_ready(unit))
}

/// 사기 효과를 반영한 전투 능력치 (70 미만이면 공격·방어·명중이 줄어든다).
fn fighter_stats(unit: &Unit) -> Attributes {
    morale_stats(unit.stats, unit.upkeep.morale_or_default())
}

fn allied_part(state: &WorldState, id: BattleId, seed: u64) -> AlliedPart {
    let mut participants = vec![player(state)];
    participants.extend(ready_units(state).map(|unit| ally(unit, state)));
    let mut setup = BattleSetup::new(id, seed, participants);
    setup.loadout = Some(skills::loadout(state));
    setup.looks = looks(state, &setup.participants, &[]);
    add_growth(state, &mut setup);
    add_ally_variants(state, &mut setup);
    add_ally_speeds(state, &mut setup);
    let morale = add_ally_temper(state, &mut setup);
    add_unit_skill_orders(state, &mut setup);
    add_player_combat(state, &mut setup);
    add_unit_combat(state, &mut setup);
    add_ranges(state, &mut setup);
    add_leadership(state, &mut setup);
    AlliedPart { setup, morale }
}

/// 조우를 만난 캐릭터 혼자의 전투 설정.
fn solo_setup(state: &WorldState, id: BattleId, seed: u64) -> Option<BattleSetup> {
    let part = allied_part(state, id, seed);
    foes_against(state, id, seed, vec![(state.character.id, part)])
}

/// 파티원이 함께 나가는 전투 설정. `members[0]` 이 활성인 캐릭터(조우를 만난 쪽)이고 적·지형은 그 상태에서 나온다.
fn joint_setup(
    state: &mut WorldState,
    id: BattleId,
    seed: u64,
    members: &[u64],
) -> Option<BattleSetup> {
    let mut parts = Vec::with_capacity(members.len());
    for &member in members {
        let part = state.with_character(member, |state| {
            (state.character.id, allied_part(state, id, seed))
        })?;
        parts.push(part);
    }
    foes_against(state, id, seed, parts)
}

/// 아군 몫들과 조우 상대를 합쳐 전투 설정을 만든다. 적·지형·진형은 활성 캐릭터(조우를 만난 쪽)의 상태에서 나온다.
fn foes_against(
    state: &WorldState,
    id: BattleId,
    seed: u64,
    parts: Vec<(EntityId, AlliedPart)>,
) -> Option<BattleSetup> {
    let encounter = state.encounter.as_ref()?;
    let species = state.catalog.species(&encounter.species)?;
    // 던전 전투 방은 방의 고정 구성이 적이고, 그 밖은 조우의 한 종이다.
    let dungeon_foes = dungeon::foes(state);
    let hostile: Vec<(EntityId, &MonsterSpecies)> = match &dungeon_foes {
        Some(foes) => foes
            .iter()
            .enumerate()
            .map(|(index, foe)| (foe_id(encounter, index), &foe.species))
            .collect(),
        None => (0..encounter.count.max(1))
            .map(|index| (foe_id(encounter, index), species))
            .collect(),
    };
    let foe_variants: Vec<Option<Variant>> = hostile
        .iter()
        .enumerate()
        .map(|(index, (id, species))| {
            let boss = dungeon_foes.as_ref().is_some_and(|foes| foes[index].leader);
            variants::foe(
                state,
                *id,
                u32::try_from(index).unwrap_or(u32::MAX),
                species,
                boss,
            )
        })
        .collect();
    let joint = parts.len() > 1;
    let owners: Vec<EntityId> = parts.iter().map(|(owner, _)| *owner).collect();
    let mut setup = BattleSetup::new(id, seed, Vec::new());
    let mut morale = MoraleTally::default();
    for (owner, part) in parts {
        morale.sum += part.morale.sum;
        morale.count += part.morale.count;
        merge_allied(&mut setup, part.setup, owner, joint);
    }
    setup.army_morale = morale.sum.checked_div(morale.count);
    let foes_from = setup.participants.len();
    match &dungeon_foes {
        Some(foes) => setup
            .participants
            .extend(foes.iter().enumerate().map(|(index, foe)| {
                let params = FoeParams {
                    species: &foe.species,
                    tier: foe.tier,
                    level: foe.level,
                    leader: foe.leader,
                    boss: foe.leader,
                    tameable: false,
                    variant: foe_variants[index].as_ref(),
                };
                build_foe(state, id, foe_id(encounter, index), &params)
            })),
        None => setup
            .participants
            .extend((0..encounter.count.max(1)).map(|index| {
                let variant = foe_variants[index as usize].as_ref();
                foe(state, id, encounter, species, index, variant)
            })),
    }
    if joint {
        roll_member_drops(
            state,
            id,
            &hostile,
            &owners[1..],
            &mut setup.participants[foes_from..],
        );
    }
    setup
        .unit_skills
        .extend(foe_skills(encounter, species, dungeon_foes.as_deref()));
    let foe_looks = looks(state, &setup.participants[foes_from..], &hostile);
    setup.looks.extend(foe_looks);
    add_foe_variants(state, &hostile, &foe_variants, &mut setup);
    add_foe_speeds(&hostile, &mut setup);
    add_temper(&hostile, &mut setup);
    setup.terrain = terrain(state);
    // 진형: 혼자 나가면 이번에 나가는 아군(플레이어 + 준비된 부대 유닛)의 칸만. 못 나가는 유닛의 칸은 건너뛴다 (D-086).
    // 여럿이 나가면 칸이 사람마다 겹칠 수 있어 자동 배치다.
    if !joint {
        let allied: Vec<EntityId> = setup
            .participants
            .iter()
            .filter(|p| p.side == Side::Allied)
            .map(|p| p.id)
            .collect();
        setup.formation = formation::for_battle(state, &allied);
    }
    Some(setup)
}

/// 공동 전투: 조우를 만난 쪽이 아닌 멤버마다 적의 드롭표를 따로 굴려 둔다 (개별 굴림, D-189). 월드 시드에 멤버를 섞어 파생하므로 같은 입력이면 같은 드롭이다.
fn roll_member_drops(
    state: &WorldState,
    id: BattleId,
    hostile: &[(EntityId, &MonsterSpecies)],
    others: &[EntityId],
    foes: &mut [BattleParticipant],
) {
    for foe in foes {
        let Some((_, species)) = hostile.iter().find(|(foe_id, _)| *foe_id == foe.id) else {
            continue;
        };
        let Some(table) = state.catalog.drops(&species.id) else {
            continue;
        };
        foe.bounty.member_drops = others
            .iter()
            .map(|owner| {
                let seed = state.world_seed.wrapping_add(owner.0);
                (*owner, roll_drops(table, seed, id.0, foe.id))
            })
            .collect();
    }
}

/// 아군 한 사람의 몫을 전투 설정에 합친다. 혼자 나가면 옛 설정과 같은 모양이고(`loadout`, 소유자 표 없음),
/// 여럿이면 캐릭터별 스킬(`loadouts`)과 유닛 소유자 표를 싣는다.
fn merge_allied(setup: &mut BattleSetup, part: BattleSetup, owner: EntityId, joint: bool) {
    let BattleSetup {
        participants,
        loadout,
        looks,
        unit_skills,
        unit_levels,
        unit_speeds,
        unit_variants,
        unit_traits,
        unit_combat,
        unit_temper,
        unit_ranges,
        unit_skill_orders,
        unit_leadership_flee,
        ..
    } = part;
    if joint {
        setup.unit_owners.extend(
            participants
                .iter()
                .filter(|p| !p.is_player_character)
                .map(|p| (p.id, owner)),
        );
        setup
            .loadouts
            .extend(loadout.map(|loadout| (owner, loadout)));
    } else {
        setup.loadout = loadout;
    }
    setup.participants.extend(participants);
    setup.looks.extend(looks);
    setup.unit_skills.extend(unit_skills);
    setup.unit_levels.extend(unit_levels);
    setup.unit_speeds.extend(unit_speeds);
    setup.unit_variants.extend(unit_variants);
    setup.unit_traits.extend(unit_traits);
    setup.unit_combat.extend(unit_combat);
    setup.unit_temper.extend(unit_temper);
    setup.unit_ranges.extend(unit_ranges);
    setup.unit_skill_orders.extend(unit_skill_orders);
    setup.unit_leadership_flee.extend(unit_leadership_flee);
}

/// 전투 배경 지형: 멈춘 캐릭터 좌표에서 정한다 (SRV-131). 던전 방 전투는 좌표와 무관하게 `dungeon` 이다.
/// 좌표를 알 수 없으면 `None` (와이어에서 생략).
fn terrain(state: &WorldState) -> Option<BattleTerrain> {
    let in_dungeon = dungeon::foes(state).is_some();
    let point = resting_point(&state.map, &state.character.position)
        .or(in_dungeon.then_some(MapPoint { x: 0.0, y: 0.0 }))?;
    battle_terrain(&state.map, point, in_dungeon)
}

/// 출전하는 포획 몬스터와 스탯 시트가 있는 용병·사병의 레벨, 포획 몬스터가 해금한 고유 스킬 (전투 시작 정보와 자동 발동에 쓴다).
/// 레벨은 표시용이다(전투 결과는 유닛 능력치로 정해진다): 규칙 버전은 그대로이고 옛 기록은 `level` 없이 재생된다.
fn add_growth(state: &WorldState, setup: &mut BattleSetup) {
    for unit in state
        .army
        .units()
        .iter()
        .filter(|unit| battle_ready(unit))
        .filter(|unit| {
            matches!(unit.kind, UnitKind::CapturedMonster { .. }) || unit.sheet.is_active()
        })
    {
        setup
            .unit_levels
            .push((unit.id, unit.growth.level_or_default()));
        let abilities: Vec<Ability> = unit
            .growth
            .skills
            .iter()
            .filter_map(|id| Ability::parse_unit_skill(id))
            .collect();
        if !abilities.is_empty() {
            setup.unit_skills.push((unit.id, abilities));
        }
    }
}

/// 적의 종별 겁을 싣는다 (D-142, 서버 전용). 중립 태도 적은 아직 전투에 나오지 않아 모두 적대(임계 15%)다.
fn add_temper(hostile: &[(EntityId, &MonsterSpecies)], setup: &mut BattleSetup) {
    for (id, species) in hostile {
        setup.unit_temper.push((
            *id,
            Temper {
                timidity: species.timidity(),
                provoked: false,
            },
        ));
    }
}

/// 출전하는 용병·병사의 스킬 사용 순서를 싣는다 (D-159 A, 규칙 23 부터 쓴다). 순서가 빈 유닛은 싣지 않는다.
fn add_unit_skill_orders(state: &WorldState, setup: &mut BattleSetup) {
    for unit in ready_units(state) {
        let order = unit_skill_order::abilities(state, unit);
        if !order.is_empty() {
            setup.unit_skill_orders.push((unit.id, order));
        }
    }
}

/// 출전하는 부대 유닛의 겁을 싣고 사기 합계를 돌려준다 (평균 사기는 합쳐서 정한다) (D-158 A, 규칙 22 부터 아군 도주에 쓴다). 포획 몬스터는 종 겁, 용병·병사는 직업 라인 겁이다.
fn add_ally_temper(state: &WorldState, setup: &mut BattleSetup) -> MoraleTally {
    let mut tally = MoraleTally::default();
    for unit in ready_units(state) {
        tally.sum += unit.upkeep.morale_or_default();
        tally.count += 1;
        setup.unit_temper.push((
            unit.id,
            Temper {
                timidity: ally_timidity(state, unit),
                provoked: false,
            },
        ));
    }
    tally
}

fn ally_timidity(state: &WorldState, unit: &Unit) -> u32 {
    match &unit.kind {
        UnitKind::CapturedMonster { species } => state
            .catalog
            .species(species)
            .map_or(JOB_TIMIDITY_DEFAULT, MonsterSpecies::timidity),
        UnitKind::Mercenary | UnitKind::Soldier => unit
            .sheet
            .job
            .as_deref()
            .and_then(|id| unit_job(&state.catalog.unit_jobs, id))
            .map_or(JOB_TIMIDITY_DEFAULT, |job| job.timidity),
    }
}

/// 출전한 포획 몬스터는 자기 종의 이동 속도를 싣는다 (D-056, 특성 효과 반영). 플레이어·용병·병사는 기준값이다.
fn add_ally_speeds(state: &WorldState, setup: &mut BattleSetup) {
    let species_of = |id: EntityId| match state.army.get(id).map(|unit| &unit.kind) {
        Some(UnitKind::CapturedMonster { species }) => state.catalog.species(species),
        _ => None,
    };
    push_speeds(setup, Side::Allied, species_of);
}

/// 적은 조우 종의 이동 속도를 싣는다 (D-056, 특성 효과 반영).
fn add_foe_speeds(hostile: &[(EntityId, &MonsterSpecies)], setup: &mut BattleSetup) {
    let species_of = |id: EntityId| {
        hostile
            .iter()
            .find(|(foe, _)| *foe == id)
            .map(|(_, species)| *species)
    };
    push_speeds(setup, Side::Hostile, species_of);
}

/// `side` 참가자 중 `species_of` 가 종을 알려 주는 유닛의 이동 속도(종 값에 특성 효과)를 기준값과 다를 때만 싣는다.
fn push_speeds<'a>(
    setup: &mut BattleSetup,
    side: Side,
    species_of: impl Fn(EntityId) -> Option<&'a MonsterSpecies>,
) {
    let traits = setup.unit_traits.clone();
    for participant in setup.participants.iter().filter(|p| p.side == side) {
        let Some(species) = species_of(participant.id) else {
            continue;
        };
        let effects = traits
            .iter()
            .find(|(id, _)| *id == participant.id)
            .map_or_else(TraitEffects::default, |(_, effects)| *effects);
        let speed = effects.speed(species.speed());
        if speed != SPEED_PERCENT_BASE {
            setup.unit_speeds.push((participant.id, speed));
        }
    }
}

/// 플레이어 캐릭터의 능력치 기반 치명타·이동 속도를 싣는다 (design/33, D-138). 이동 속도가 기준이면 싣지 않는다.
fn add_player_combat(state: &WorldState, setup: &mut BattleSetup) {
    let derived = combat_derived(&state.character, &state.catalog.items);
    let id = state.character.id;
    setup.unit_combat.push((
        id,
        UnitCombat {
            crit_basis_points: derived.crit_basis_points,
            attack_speed_percent: derived.attack_speed_percent,
        },
    ));
    if derived.move_speed_percent != SPEED_PERCENT_BASE {
        setup.unit_speeds.push((id, derived.move_speed_percent));
    }
}

/// 출전하는 스탯 시트 유닛(용병·병사·포획 몬스터)의 능력치 기반 치명타·이동·공격 속도를 싣는다 (소유자 2026-12-17, 규칙 19).
/// 시트가 없는 유닛은 싣지 않아 종 값 그대로다. 포획 몬스터의 이동 속도는 종 속도에 능력치 배율을 곱한 값으로 `add_speeds` 의 항목을 대신한다.
fn add_unit_combat(state: &WorldState, setup: &mut BattleSetup) {
    for unit in ready_units(state) {
        let Some(derived) = unit_combat::derived(state, unit) else {
            continue;
        };
        setup.unit_combat.push((
            unit.id,
            UnitCombat {
                crit_basis_points: derived.crit_basis_points,
                attack_speed_percent: derived.attack_speed_percent,
            },
        ));
        setup.unit_speeds.retain(|(id, _)| *id != unit.id);
        if derived.move_speed_percent != SPEED_PERCENT_BASE {
            setup
                .unit_speeds
                .push((unit.id, derived.move_speed_percent));
        }
    }
}

/// 통솔 효과를 싣는다 (design/34 H-2, D-162, 규칙 27): 지휘 상한 안의 부대 유닛만, 종류별로 전투력(공격·방어·명중)을 키우고 아군 도주 보정을 정한다.
/// 전투력은 참가자 능력치에 미리 곱해 기록에 남는다(옛 버전 재생은 기록된 능력치 그대로). 플레이어 본인과 상한 밖 유닛은 효과가 없다.
fn add_leadership(state: &WorldState, setup: &mut BattleSetup) {
    let led_units = leadership::within_cap(state, ready_units(state));
    let led = leadership::led(state, led_units.len());
    for unit in led_units {
        let kind = kind_of(&unit.kind);
        setup
            .unit_leadership_flee
            .push((unit.id, flee_scale(kind, led)));
        let bonus = power_bonus_permille(kind, led);
        if let Some(participant) = setup.participants.iter_mut().find(|p| p.id == unit.id) {
            let stats = &mut participant.stats;
            stats.attack = apply_power(stats.attack, bonus);
            stats.defense = apply_power(stats.defense, bonus);
            stats.accuracy = apply_power(stats.accuracy, bonus);
        }
    }
}

/// 일반 공격 사거리를 싣는다 (D-901·D-902, 규칙 24): 플레이어는 장착 무기(아이템 `attack_range` 우선), 출전한 부대 유닛은 직업 라인, 몬스터는 근접이라 싣지 않는다.
/// 근접 사거리는 기본값이므로 그보다 긴 유닛만 싣는다.
fn add_ranges(state: &WorldState, setup: &mut BattleSetup) {
    let melee = setup.config.melee_range;
    let weapon = state
        .character
        .equipment
        .weapon
        .as_ref()
        .and_then(|id| state.catalog.items.iter().find(|item| &item.id == id));
    let player = weapon_attack_range(
        weapon.and_then(|item| item.weapon_type),
        weapon.and_then(|item| item.attack_range),
    );
    let units = ready_units(state).filter_map(|unit| {
        let job = unit.sheet.job.as_ref()?;
        let def = state.catalog.unit_jobs.iter().find(|def| &def.id == job)?;
        Some((unit.id, line_attack_range(def.line)))
    });
    let ranges = once((state.character.id, player)).chain(units);
    setup
        .unit_ranges
        .extend(ranges.filter(|(_, range)| *range > melee));
}

fn player(state: &WorldState) -> BattleParticipant {
    let character: &Character = &state.character;
    BattleParticipant {
        id: character.id,
        side: Side::Allied,
        is_player_character: true,
        stats: effective::stats(state),
        hp: character.hp,
        mp: character.mp,
        tactic: state.tactic,
        tame: None,
        taming_skill: skills::taming_mastery(character),
        bounty: Bounty::default(),
    }
}

fn ally(unit: &Unit, state: &WorldState) -> BattleParticipant {
    BattleParticipant {
        id: unit.id,
        side: Side::Allied,
        is_player_character: false,
        stats: fighter_stats(unit),
        hp: unit.hp,
        mp: unit.stats.max_mp,
        tactic: state.tactic,
        tame: None,
        taming_skill: 0,
        bounty: Bounty::default(),
    }
}

/// `index` 번째 적 참가자 (번호는 `encounter.id + index`). 드롭은 월드 시드·전투 ID·개체 ID 에서 파생해 미리 굴린다
/// (같은 입력이면 같은 드롭, 재시작 뒤 재구성도 같다). 마리마다 따로 굴리므로 전리품은 쓰러뜨린 마릿수만큼 늘어난다.
/// 능력치는 조우의 레벨이고 (D-054), 깊음 이상에서 무리가 둘 이상이면 0번이 우두머리다: 더 세고 보상이 크다.
fn foe(
    state: &WorldState,
    id: BattleId,
    encounter: &Encounter,
    species: &MonsterSpecies,
    index: u32,
    variant: Option<&Variant>,
) -> BattleParticipant {
    let tier = DepthTier::from_index(encounter.depth);
    let params = FoeParams {
        species,
        tier,
        level: encounter.level,
        leader: is_leader(encounter, tier, index),
        boss: false,
        tameable: true,
        variant,
    };
    build_foe(state, id, foe_id(encounter, index), &params)
}

/// 이 조우의 `index` 번째 적이 우두머리인가 (깊음 이상에서 무리가 둘 이상이면 0번).
fn is_leader(encounter: &Encounter, tier: DepthTier, index: u32) -> bool {
    index == 0 && tier.has_leader() && encounter.count > 1
}

/// 적 참가자별 쓰는 카탈로그 스킬 (D-081): 종의 `skills` 에 우두머리면 `leader_skills` 를 더한다.
fn foe_skills(
    encounter: &Encounter,
    species: &MonsterSpecies,
    dungeon_foes: Option<&[dungeon::DungeonFoe]>,
) -> Vec<(EntityId, Vec<Ability>)> {
    let abilities = |species: &MonsterSpecies, leader: bool| -> Vec<Ability> {
        let extra = if leader {
            &species.leader_skills[..]
        } else {
            &[]
        };
        let mut list: Vec<Ability> = Vec::new();
        for id in species.skills.iter().chain(extra) {
            if let Some(ability) = Ability::parse_skill(id)
                && !list.contains(&ability)
            {
                list.push(ability);
            }
        }
        list
    };
    let rows: Vec<(EntityId, Vec<Ability>)> = match dungeon_foes {
        Some(foes) => foes
            .iter()
            .enumerate()
            .map(|(index, foe)| {
                (
                    foe_id(encounter, index),
                    abilities(&foe.species, foe.leader),
                )
            })
            .collect(),
        None => {
            let tier = DepthTier::from_index(encounter.depth);
            (0..encounter.count.max(1))
                .map(|index| {
                    let leader = is_leader(encounter, tier, index);
                    (foe_id(encounter, index), abilities(species, leader))
                })
                .collect()
        }
    };
    rows.into_iter()
        .filter(|(_, list)| !list.is_empty())
        .collect()
}

/// 적 개체 번호: 조우 번호에서 순서대로.
fn foe_id(encounter: &Encounter, index: impl TryInto<u64>) -> EntityId {
    EntityId(encounter.id.0 + index.try_into().unwrap_or(0))
}

fn build_foe(
    state: &WorldState,
    id: BattleId,
    foe_id: EntityId,
    params: &FoeParams<'_>,
) -> BattleParticipant {
    let FoeParams {
        species,
        tier,
        level,
        leader,
        boss,
        tameable,
        variant,
    } = *params;
    let drops = state
        .catalog
        .drops(&species.id)
        .map(|table| roll_drops(table, state.world_seed, id.0, foe_id))
        .unwrap_or_default();
    let traits = &state.catalog.variant_traits;
    let effects = variant.map_or_else(TraitEffects::default, |variant| {
        resolve_effects(variant, traits)
    });
    let rarity = variant.and_then(|variant| variant.rarity);
    let base = variant_stats(species, level.max(1), variant, traits);
    let stats = if leader { leader_stats(base) } else { base };
    BattleParticipant {
        id: foe_id,
        side: Side::Hostile,
        is_player_character: false,
        stats,
        hp: stats.max_hp,
        mp: stats.max_mp,
        tactic: Tactic::default(),
        tame: if tameable {
            TameProfile::from_species(species)
        } else {
            None
        },
        taming_skill: 0,
        bounty: Bounty {
            boss,
            experience: scaled_reward(
                scaled_xp(
                    u32::try_from(species.exp_reward).unwrap_or(u32::MAX),
                    rarity,
                ),
                tier,
                leader,
            ),
            gold: effects.gold(scaled_reward(species.gold_reward, tier, leader)),
            drops,
            member_drops: Vec::new(),
        },
    }
}

/// 참가자별 외형 단서 (스프라이트 선택용): 플레이어는 직업·든 무기 계열, 용병은 표시, 포획 개체와 적은 종.
fn looks(
    state: &WorldState,
    participants: &[BattleParticipant],
    hostile: &[(EntityId, &MonsterSpecies)],
) -> Vec<(EntityId, UnitLook)> {
    participants
        .iter()
        .map(|participant| {
            let look = if participant.is_player_character {
                UnitLook {
                    job: Some(state.character.job),
                    weapon_type: equipped_weapon_type(state),
                    ..UnitLook::default()
                }
            } else if participant.side == Side::Hostile {
                UnitLook {
                    species: hostile
                        .iter()
                        .find(|(id, _)| *id == participant.id)
                        .map(|(_, species)| species.id.clone()),
                    ..UnitLook::default()
                }
            } else {
                ally_look(state.army.get(participant.id))
            };
            (participant.id, look)
        })
        .collect()
}

fn ally_look(unit: Option<&Unit>) -> UnitLook {
    match unit.map(|unit| &unit.kind) {
        Some(UnitKind::Mercenary) => UnitLook {
            mercenary: true,
            ..UnitLook::default()
        },
        Some(UnitKind::CapturedMonster { species }) => UnitLook {
            species: Some(species.clone()),
            ..UnitLook::default()
        },
        Some(UnitKind::Soldier) | None => UnitLook::default(),
    }
}

fn equipped_weapon_type(state: &WorldState) -> Option<WeaponType> {
    let id = state.character.equipment.weapon.as_ref()?;
    state
        .catalog
        .items
        .iter()
        .find(|item| &item.id == id)
        .and_then(|item| item.weapon_type)
}

/// 적 몬스터의 개체 변이와 그 전투 효과를 싣는다 (D-045). 변이 없는 유닛은 싣지 않는다.
fn add_foe_variants(
    state: &WorldState,
    hostile: &[(EntityId, &MonsterSpecies)],
    foe_variants: &[Option<Variant>],
    setup: &mut BattleSetup,
) {
    for ((id, _), variant) in hostile.iter().zip(foe_variants) {
        if let Some(variant) = variant {
            put_variant(state, setup, *id, variant);
        }
    }
}

/// 출전한 포획 몬스터 아군의 개체 변이와 그 전투 효과를 싣는다 (D-045).
fn add_ally_variants(state: &WorldState, setup: &mut BattleSetup) {
    for unit in
        ready_units(state).filter(|unit| matches!(unit.kind, UnitKind::CapturedMonster { .. }))
    {
        if let Some(variant) = &unit.growth.variant {
            put_variant(state, setup, unit.id, variant);
        }
    }
}

fn put_variant(state: &WorldState, setup: &mut BattleSetup, id: EntityId, variant: &Variant) {
    setup.unit_variants.push((id, variant.clone()));
    let effects = resolve_effects(variant, &state.catalog.variant_traits);
    if !effects.is_empty() {
        setup.unit_traits.push((id, effects));
    }
}
