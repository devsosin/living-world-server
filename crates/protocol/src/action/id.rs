//! PHASE 0 비전투 행동 ID.

use serde::{Deserialize, Serialize};

/// 행동 ID. 조회 전용 `inspect` 는 읽기라 포함하지 않는다. 전투 입력은 `BattleInput`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionId {
    /// `target_id` = 장소(`LocationId`).
    MoveToLocation,
    /// `target` = 목적지 좌표 `{x, y}`(0~100). 서버가 길찾기로 경로를 정한다. 도달 불가면 `UNREACHABLE`.
    MoveToPoint,
    /// 대상 없음. 그 자리에서 멈춘다 (노선 위면 `stopped_on_route`, 지점 이동이면 `at_point`).
    CancelMove,
    /// `target_id` = 보류 중인 포획 개체(`pending_tamed`)의 개체 ID(문자열). 부대가 가득 차면 `SQUAD_FULL`.
    EnlistUnit,
    /// `target_id` = 부대 유닛 또는 보류 중인 포획 개체의 개체 ID(문자열).
    ReleaseUnit,
    /// `target_id` = `attack` | `balanced` | `retreat`.
    SetTactic,
    /// `formation` = `{ cells: [{ unit_id, col, row }] }`: 전체 교체, 빈 `cells` 는 해제(자동 배치). 즉시 끝나고 전투 중에는 못 쓴다. 오류는 `INVALID_ACTION`.
    SetFormation,
    /// `target_id` = 보류 중인 포획 개체, `replace_target_id` = 방생할 부대 유닛. 부대가 가득 찼을 때 교체한다.
    ReplaceUnit,
    /// 대상 없음. 휴식하며 HP·MP 를 회복한다.
    Rest,
    /// `target_id` = 사건 ID(`world.events[].id`), 선택 `kind`·`amount`. 사건이 활성이 아니면 `EVENT_NOT_ACTIVE`.
    ContributeEvent,
    /// `target_id` = 주변 항목 ID(`nearby.entries[].id`). 서버가 그 개체의 현재 위치로 길찾기해 이동을 시작한다(응답은 `move_to_point` 와 같다). 더는 보이지 않으면 `TARGET_NOT_FOUND`.
    ApproachNearby,
    /// `mode` = `walk` | `run`. 이동 중에만 쓴다(아니면 `INVALID_ACTION`). 경로를 다시 찾지 않고 남은 구간의 속도·도착 시각만 다시 계산한다.
    SetMoveMode,
    /// 대상 없음. 전투 뒤 멈춘 이동(`paused_move`)을 이어 간다. 멈춘 이동이 없으면 `INVALID_ACTION`. 응답은 `move_to_point` 와 같다.
    ResumeMove,
    /// `target_id` = 가방의 장비 아이템, 선택 `slot`(장신구만: `accessory_1`·`accessory_2`). 교체한 장비는 가방으로 돌아간다.
    EquipItem,
    /// `slot` = 벗을 칸. 가방이 가득 차면 `BAG_FULL`.
    UnequipItem,
    /// `target_id` = 소모품. 전투 밖에서만.
    UseItem,
    /// `target_id` = 가방의 아이템, `count`.
    DiscardItem,
    /// `target_id` = `pending_loot` 항목의 아이템 ID. 칸이 없으면 `BAG_FULL`.
    ClaimLoot,
    /// `target_id` = 시작 무기 ID(`character.starting_weapon_options[].item`). 한 번만, 직업은 정하지 않는다(D-029 정정).
    ChooseStartingWeapon,
    /// `target_id` = 기본 직업 ID(`character.class_options[].job`). `adventurer` 에서 한 번만, 요건을 채운 후보만 나온다.
    ChooseClass,
    /// `target_id` = 직업 ID(`character.class_options[].job`). 직업을 고른 뒤의 전직, 요건을 채운 후보만 나온다.
    AdvanceClass,
    /// `target_id` = `nearby.entries[].id`(흔적).
    InvestigateSign,
    /// `target_id` = 던전 ID(`dungeon_entrances[].dungeon_id`).
    EnterDungeon,
    /// `target_id` = 방 ID(`dungeon.next_choices[].room_id`).
    ChooseRoom,
    /// `choice` = `attempt` | `ignore`.
    ResolveTrap,
    /// 대상 없음. 휴식 방을 1회 쓴다.
    UseRestRoom,
    /// 대상 없음. 던전을 포기한다.
    LeaveDungeon,
    /// `target_id` = 상점 재고 아이템, `count`.
    BuyItem,
    /// `target_id` = 가방의 아이템, `count`.
    SellItem,
    /// `filter` = `materials`.
    SellBulk,
    /// `target_id` = 주점 후보 ID.
    RecruitMercenary,
    /// `target_id` = 용병 유닛 개체 ID(문자열).
    DismissUnit,
    /// `target_id` = 부대 포획 몬스터의 유닛 ID(문자열). 식량 1, 유닛당 게임 하루 1회, 유대감 +3 (D-043 C).
    FeedUnit,
    /// `target_id` = `npcs_here[].npc_id`. 지금 장소의 NPC 에게만, `can_talk` 일 때만. 대화를 열고 `dialogue_line` 이벤트가 온다. 다른 장소의 NPC 는 `NOT_AT_NPC`, 모르는 NPC 는 `TARGET_NOT_FOUND`.
    TalkNpc,
    /// `target_id` = 열린 대화의 `dialogue_id`, `choice_id` = 마지막 `dialogue_line.choices[].choice_id`. 선택지에 묶인 행동(`choose_class`·`advance_class`)은 평소와 같은 검증을 거친다. 모르는 대화·선택지는 `TARGET_NOT_FOUND`, 같은 선택의 되풀이는 첫 결과를 그대로 돌려준다(멱등).
    DialogueChoose,
    /// `target_id` = 스탯 ID(`str`·`vit`·`agi`·`int`), `amount` 는 생략하거나 1(그 밖은 `INVALID_ACTION`, 배분은 1포인트씩). 미배분 포인트가 모자라면 `NO_UNSPENT_POINTS`, 전투 중이면 `IN_BATTLE`. **확정이고 되돌릴 수 없다**(재분배 없음, D-126 C).
    AllocateStat,
    /// 대상 없음. 정착지(`Settlement`)의 훈련장 허수아비를 한 번 친다: 스태미나 2 와 게임 6초, 근접(검·단검·맨손)은 힘, 지팡이는 지능의 수련 막대를 채운다(활은 거절). 정지해 있고 전투·던전 밖일 때만, 요청 간격이 너무 짧으면 `ON_COOLDOWN`, 스태미나가 모자라면 `INVALID_ACTION`. +1 이 나면 `stat_trained` 가 온다 (되돌릴 수 없다).
    TrainDummy,
    /// 대상 없음. 자동 수련을 켠다: 서버가 정착지 훈련장 허수아비를 쿨다운 간격으로 대신 친다(무기가 지팡이면 지능, 그 밖의 근접은 힘; 활은 `INVALID_ACTION`). `train_dummy` 와 같은 조건(정착지에 정지, 전투·던전 밖)이고 스태미나가 모자라거나 칠 스탯이 상한·일 상한이면 `INVALID_ACTION`이다. 이미 켜져 있으면 성공(멱등). 켜 있는 동안 `train_dummy` 는 `INVALID_ACTION`. 타격마다 이벤트는 없고 `state_version` 만 오르며, 시작할 때·`gained` 가 바뀔 때·멈출 때만 `training_progress` 가 온다. 스냅샷 `character.auto_training` 이 세션을 보인다. 멈춤: 스태미나 0, 정착지 이탈, 신호 30초 끊김, 상한, 전투·이동·휴식 시작.
    StartTraining,
    /// 대상 없음. 자동 수련을 끈다. 꺼져 있으면 성공(멱등, 이벤트 없음). 켜져 있었으면 `training_progress`(`stopped` = `manual`) 가 온다.
    StopTraining,
    /// `target_id` = `dialogue_id`. 대화를 닫는다(`dialogue_ended`, `outcome` = `left`). 이미 닫힌 대화는 같은 응답을 돌려준다.
    DialogueEnd,
    /// `target_id` = 부대 유닛의 개체 ID(문자열), `choice_id` = 스탯 ID(`str`·`vit`·`agi`·`int`, `target_id` 는 유닛이라 스탯은 요청의 `choice_id` 에 싣는다), `amount` 는 생략하거나 1(그 밖은 `INVALID_ACTION`). 스탯 시트가 있는 유닛(새로 고용한 용병·종 표가 있는 포획 몬스터)만, 전투·접근 중이면 `IN_BATTLE`, 던전 안이면 `INVALID_ACTION`, 모르는 유닛은 `TARGET_NOT_FOUND`, 시트가 없는 유닛과 그 스탯이 희귀도 상한에 닿았으면 `INVALID_ACTION`, 미배분 포인트가 없으면 `NO_UNSPENT_POINTS`. **확정이고 되돌릴 수 없다**. 성공하면 `unit_stat_allocated`. 같은 멱등 키의 재전송은 포인트를 다시 쓰지 않는다.
    AllocateUnitStat,
    /// `target_id` = 부대 유닛의 개체 ID(문자열). 직업이 있는 용병·사병을 같은 라인의 다음 단계로 승급한다 (직업 변경은 없다). **골드는 들지 않고 조건만 본다**(D-147): 유닛 레벨(2단계 100, 3단계 400), 승전 참가 150·6,000회, 근속 20·200일, 라인 주특기 카운터(검 근접 적중 1,500·8,000, 방패 피격 1,000·6,000, 척후 회피 1,000·6,000, 마법 MP 스킬 800·5,000), 승급 순간 사기 60 이상, 최근 7 게임일에 체불·굶음 없음, 최종 단계(2→3)는 보스 방 승리 동행 1회. 희귀도는 횟수를 바꾸지 않고 최종 단계만 정한다(일반 2, 그 밖은 3). 조건별 진행은 스냅샷 `army.units[].job.next.progress`. 전투·접근 중이면 `IN_BATTLE`, 던전 안·직업 없음·라인의 끝·희귀도 상한은 `INVALID_ACTION`, 모르는 유닛은 `TARGET_NOT_FOUND`, 레벨이 모자라면 `LEVEL_TOO_LOW`, 그 밖의 조건이 모자라면 `PROMOTE_CONDITION_UNMET`(메시지에 사유). **되돌릴 수 없다**. 성공하면 `unit_promoted`(`gold_spent` 는 항상 0).
    PromoteUnit,
    /// `target_id` = 부대 유닛 ID(직업이 있는 용병·병사), `skills` = 켜 둔 스킬 ID 를 쓸 순서대로(`army.units[].skill_options` 안, 중복·`skill_slots` 초과는 `INVALID_ACTION`). `skills` 를 생략하면 기본 순서로 되돌리고 빈 목록은 모든 스킬을 끈다. 전투 중에는 못 쓴다(다음 전투부터 적용).
    SetUnitSkillOrder,
    /// 대상 없음. 새 파티를 만든다 (혼자는 파티가 아니라 첫 초대를 수락할 때까지 파티장 한 명짜리로 남는다). 이미 파티에 있으면 `ALREADY_IN_PARTY`.
    PartyCreate,
    /// `target_id` = 초대할 캐릭터의 이름 또는 캐릭터 참조(숫자 문자열). 파티가 없으면 먼저 만든다. 파티장만(`NOT_PARTY_LEADER`), 정원(멤버 + 유효한 초대)이 차면 `PARTY_FULL`, 상대가 이미 파티에 있으면 `ALREADY_IN_PARTY`, 같은 사람에게 유효한 초대가 있거나 자기 자신이면 `INVALID_ACTION`, 모르는 캐릭터는 `TARGET_NOT_FOUND`. 초대는 실시간 60초 뒤 만료한다. 상대에게 `party_invite_received`.
    PartyInvite,
    /// `target_id` = 받은 초대의 `invite_id`. 만료됐으면 `INVITE_EXPIRED`, 내 초대가 아니거나 없으면 `INVALID_ACTION`, 이미 파티에 있으면 `ALREADY_IN_PARTY`, 정원이 찼으면 `PARTY_FULL`.
    PartyAccept,
    /// `target_id` = 받은 초대의 `invite_id`. 거절한다.
    PartyDecline,
    /// 대상 없음. 파티를 떠난다 (파티장이면 다음 멤버가 이어받고, 둘만 있었으면 해산).
    PartyLeave,
    /// `target_id` = 멤버의 캐릭터 참조. 파티장만 (`NOT_PARTY_LEADER`).
    PartyKick,
    /// `target_id` = 새 파티장이 될 멤버의 캐릭터 참조. 파티장만 (`NOT_PARTY_LEADER`).
    PartyTransfer,
    /// 대상 없음. 파티를 해산한다. 파티장만 (`NOT_PARTY_LEADER`).
    PartyDisband,
    /// `target` = 목적지 좌표, `mode` = 이동 수단(생략하면 걷기). 파티장만 (`NOT_PARTY_LEADER`). 파티장과 **같은 자리**에 쉬고 있는 접속 중인 파티원이 한 명 이상 있어야 하고(없으면 `INVALID_ACTION`), 길이 없으면 `UNREACHABLE` 같은 이동 오류다. 준비 확인 중이거나 이미 한 건 진행 중이면 `INVALID_ACTION`. 제안자는 바로 준비한다. 멤버에게 `party_move_proposed`, 준비 확인은 실시간 30초(D-187): 전원이 준비하면 즉시, 아니면 마감에 준비한 멤버만 출발하고 나머지는 파티에 남은 채 제자리에 머문다. 파티는 가장 느린 멤버의 시간표로 함께 가고 이동 중 조우 판정은 파티 단위로 한 번이다.
    PartyProposeMove,
    /// `target_id` = 준비 확인의 `move_id`, `ready` = 준비 여부(생략하면 준비). 마감 전에는 답을 바꿀 수 있다. 확인이 없거나 끝났으면 `TARGET_NOT_FOUND`, 답할 수 없는 자리의 멤버면 `INVALID_ACTION`.
    PartyReady,
    /// `target_id` = 출발한 이동의 `move_id`. "따로 가기": 내 이동만 지금 보간 지점에서 멈추고 파티에는 남는다. 파티와 함께 가는 중이 아니면 `TARGET_NOT_FOUND`. 나에게 `party_move_ended`(`split`).
    PartySplit,
}
