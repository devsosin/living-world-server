//! 고정 사례: 정적 월드에서 서버가 만드는 것과 같은 입력 요약·요청으로 만들고, 응답을 서버와 같은 검증으로 판정한다.

use living_world_ai_client::{
    ChiefBrief, DialogueBrief, QuestBrief, QuestOptionBrief, SeenProposals, StagingBrief,
    ValidationContext, WorldBrief, chief_brief, chief_request, dialogue_request, parse_body,
    parse_dialogue_lines, parse_quest, parse_staging, quest_request, staging_request, validate,
    world_brief, world_request,
};
use living_world_domain::time::GameTime;
use living_world_domain::world::{StaticWorld, static_world};
use living_world_protocol::{AiLayer, ProposalBody, ProposalEnvelope, RejectReason};
use living_world_rules::events::SpawnContext;
use living_world_rules::quest::template as quest_template;
use llmapi::LlmRequest;
use serde_json::Value;

const NOW: GameTime = GameTime(10_000_000);

/// 사례 하나: 등급, 이름, 보낼 요청, 응답 판정.
pub struct Case {
    pub tier: &'static str,
    pub name: String,
    pub request: LlmRequest,
    pub check: Box<dyn Fn(&str) -> Verdict>,
}

/// 판정: 형식(스키마)을 지켰는가, 서버 검증까지 통과했는가, 거부 사유.
pub struct Verdict {
    pub schema_valid: bool,
    pub server_valid: bool,
    pub reason: Option<String>,
}

pub fn all_cases() -> Vec<Case> {
    let world = static_world().expect("내장 월드");
    let mut cases = world_cases(&world);
    cases.extend(chief_cases(&world));
    cases.extend(npc_cases(&world));
    cases
}

fn ctx<'a>(world: &'a StaticWorld, risk: u8, trade_blocked: bool) -> ValidationContext<'a> {
    ValidationContext {
        state_version: 100,
        max_stale_versions: 50,
        now: NOW,
        factions: &world.factions,
        territories: &world.territories,
        regions: &world.map.regions,
        events: &[],
        risk,
        trade_blocked,
    }
}

fn judge(
    layer: AiLayer,
    proposer: String,
    world: StaticWorld,
    risk: u8,
    blocked: bool,
) -> Box<dyn Fn(&str) -> Verdict> {
    Box::new(move |text| {
        let body: Result<ProposalBody, RejectReason> = parse_body(layer, text);
        let body = match body {
            Ok(body) => body,
            Err(reason) => {
                return Verdict {
                    schema_valid: false,
                    server_valid: false,
                    reason: Some(reason.code().to_owned()),
                };
            }
        };
        let envelope = ProposalEnvelope {
            proposal_id: "cmp".into(),
            layer,
            proposer: proposer.clone(),
            based_on_version: 100,
            body,
        };
        let result = validate(
            &envelope,
            &ctx(&world, risk, blocked),
            &mut SeenProposals::new(),
        );
        Verdict {
            schema_valid: true,
            server_valid: result.is_ok(),
            reason: result.err().map(|reason| reason.code().to_owned()),
        }
    })
}

fn chief_cases(world: &StaticWorld) -> Vec<Case> {
    let specs: [(&str, usize, u32, u32, u8, bool); 4] = [
        ("기본", 0, 60, 30, 20, false),
        ("식량 부족", 0, 8, 30, 40, false),
        ("병력 충분·위험 높음", 0, 80, 90, 75, false),
        ("교역 막힘", 1, 25, 20, 30, true),
    ];
    specs
        .into_iter()
        .map(|(name, index, food, troops, risk, blocked)| {
            let mut world = world.clone();
            world.factions[index].resources.food = food;
            world.factions[index].resources.troops = troops;
            let own = world.factions[index].clone();
            let brief: ChiefBrief = chief_brief(&own, &world.factions, risk, blocked);
            Case {
                tier: "chief",
                name: format!("chief/{name}"),
                request: chief_request(&brief),
                check: judge(AiLayer::Chief, own.id.0.clone(), world, risk, blocked),
            }
        })
        .collect()
}

fn world_cases(world: &StaticWorld) -> Vec<Case> {
    let spawn = SpawnContext {
        now: NOW,
        regions: &world.map.regions,
        territories: &world.territories,
        factions: &world.factions,
        events: &[],
    };
    let full: WorldBrief = world_brief(&spawn);
    let recents: [(&str, Vec<&str>, usize); 4] = [
        ("전체 선택지", vec![], 6),
        ("몬스터·정찰 직후", vec!["monster_surge", "scout_patrol"], 6),
        ("식량 사건 직후", vec!["orc_food_shortage"], 6),
        ("선택지 둘", vec![], 2),
    ];
    recents
        .into_iter()
        .map(|(name, recent, keep)| {
            let mut brief = full.clone();
            brief.options.truncate(keep);
            brief.recent_events = recent.into_iter().map(str::to_owned).collect();
            Case {
                tier: "world",
                name: format!("world/{name}"),
                request: world_request(&brief),
                check: judge(AiLayer::World, "world".into(), world.clone(), 20, false),
            }
        })
        .collect()
}

fn npc_cases(world: &StaticWorld) -> Vec<Case> {
    let mut cases = dialogue_cases(world);
    cases.extend(staging_cases());
    cases.push(quest_case());
    cases
}

/// 대사 사례: 성격 키워드와 성격 데이터는 내장 월드의 NPC 정의에서 읽는다 (SRV-479).
fn dialogue_cases(world: &StaticWorld) -> Vec<Case> {
    let mut cases = Vec::new();
    let dialogues = [
        (
            "경비 대장 브란",
            "gate_captain",
            "watch",
            vec!["플레이어가 성문 밖 쥐를 잡아 준 적이 있다."],
            vec![
                "어서 오게. 성문 밖은 위험하니 조심하게.",
                "전투에서 3번 이기고 오면 수고비 30골드를 주지.",
            ],
        ),
        (
            "주점 주인 마르타",
            "gate_innkeeper",
            "innkeeper",
            vec![],
            vec![
                "어서 와요! 방은 하룻밤에 20골드예요.",
                "배고프면 따뜻한 수프도 있어요.",
            ],
        ),
    ];
    for (speaker, npc_id, role, memory, lines) in dialogues {
        let npc = world
            .npcs
            .iter()
            .find(|npc| npc.id.0 == npc_id)
            .expect("내장 NPC");
        let brief = DialogueBrief {
            speaker: speaker.into(),
            role: role.into(),
            traits: npc.traits.clone(),
            persona: npc.persona.clone(),
            opening: None,
            topic: None,
            places: Vec::new(),
            memory: memory.into_iter().map(str::to_owned).collect(),
            lines: lines.into_iter().map(str::to_owned).collect(),
        };
        cases.push(Case {
            tier: "npc",
            name: format!("npc/대사 {speaker}"),
            request: dialogue_request(&brief),
            check: Box::new(move |text| {
                let json_ok = has_key(text, "lines");
                match parse_dialogue_lines(&brief, text) {
                    Ok(lines) => {
                        let all = lines.iter().all(Option::is_some);
                        Verdict {
                            schema_valid: true,
                            server_valid: all,
                            reason: (!all).then(|| "일부 줄이 사실 검사에 걸림".to_owned()),
                        }
                    }
                    Err(reason) => Verdict {
                        schema_valid: json_ok,
                        server_valid: false,
                        reason: Some(reason.code().to_owned()),
                    },
                }
            }),
        });
    }
    cases
}

fn staging_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    let staging = [
        (
            "world_event_started",
            "국경 정찰 요청이 시작되었다. 레드팽 오크 쪽 국경 숲에서 이상한 움직임이 보고되었다.",
        ),
        (
            "world_event_ended",
            "마을 보급 부족이 해소되었다. 기여한 모험가 12명에게 감사가 전해졌다.",
        ),
    ];
    for (kind, text) in staging {
        let brief = StagingBrief {
            kind: kind.into(),
            text: text.into(),
        };
        let template = brief.text.clone();
        cases.push(Case {
            tier: "npc",
            name: format!("npc/연출 {kind}"),
            request: staging_request(&brief),
            check: Box::new(move |raw| {
                let json_ok = has_key(raw, "text");
                match parse_staging(&template, raw) {
                    Ok(_) => Verdict {
                        schema_valid: true,
                        server_valid: true,
                        reason: None,
                    },
                    Err(reason) => Verdict {
                        schema_valid: json_ok,
                        server_valid: false,
                        reason: Some(reason.code().to_owned()),
                    },
                }
            }),
        });
    }
    cases
}

fn quest_case() -> Case {
    let options: Vec<QuestOptionBrief> = ["rat_cull", "farm_errand", "patrol_beasts"]
        .iter()
        .filter_map(|id| quest_template(id))
        .map(|t| QuestOptionBrief {
            template_id: t.id.to_owned(),
            title: t.title.to_owned(),
            offer: t.offer.to_owned(),
        })
        .collect();
    let allowed: Vec<String> = options.iter().map(|o| o.template_id.clone()).collect();
    let brief = QuestBrief {
        speaker: "경비 대장 브란".into(),
        role: "watch".into(),
        traits: vec!["과묵함".into()],
        persona: None,
        memory: vec!["플레이어는 전투 경험이 적은 초보 모험가다.".into()],
        options,
    };
    Case {
        tier: "npc",
        name: "npc/의뢰 제안 브란".into(),
        request: quest_request(&brief),
        check: Box::new(move |raw| {
            let json_ok = has_key(raw, "template_id");
            match parse_quest(&allowed, raw) {
                Ok(_) => Verdict {
                    schema_valid: true,
                    server_valid: true,
                    reason: None,
                },
                Err(reason) => Verdict {
                    schema_valid: json_ok,
                    server_valid: false,
                    reason: Some(reason.code().to_owned()),
                },
            }
        }),
    }
}

fn has_key(text: &str, key: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|value| value.get(key).is_some())
}
