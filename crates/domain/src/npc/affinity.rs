//! NPC 호감도 (design/35 §3, D-155 B): 캐릭터·NPC 쌍마다 서버만 아는 0~100 값과 거친 진행 구간.
//! 값은 스냅샷·API·AI 컨텍스트 어디에도 나가지 않고, 나가는 것은 구간 ID(`AffinityBand`)뿐이다.

use serde::{Deserialize, Serialize};

/// 호감도 상한.
pub const AFFINITY_MAX: u32 = 100;

/// 진행 구간 (가설): 0~19 낯선 사이, 20~49 안면, 50~79 신뢰, 80~100 제자. 숨은 의뢰의 해금도 이 경계를 쓴다.
pub const BAND_STARTS: [u32; 4] = [0, 20, 50, 80];

/// 호감도의 거친 구간. 이 ID 가 클라이언트가 보는 "구간 문구 ID"이고 인사 템플릿·AI 말투 힌트를 고른다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AffinityBand {
    /// 낯선 사이 (0~19).
    Stranger,
    /// 안면 (20~49).
    Acquaintance,
    /// 신뢰 (50~79).
    Trusted,
    /// 제자 (80~100).
    Disciple,
}

impl AffinityBand {
    /// 값이 속한 구간.
    pub fn of(value: u32) -> AffinityBand {
        match value {
            0..20 => AffinityBand::Stranger,
            20..50 => AffinityBand::Acquaintance,
            50..80 => AffinityBand::Trusted,
            _ => AffinityBand::Disciple,
        }
    }

    /// AI 대사에 주는 말투 힌트 (거리감만 담고 수치·사실은 없다).
    pub fn tone_hint(self) -> &'static str {
        match self {
            AffinityBand::Stranger => "아직 낯선 사이라 격식을 차리고 거리를 둔다",
            AffinityBand::Acquaintance => "안면이 있어 조금 편하게 말한다",
            AffinityBand::Trusted => "신뢰하는 사이라 속내를 조금 드러낸다",
            AffinityBand::Disciple => "제자로 아껴 허물없이 가르치듯 말한다",
        }
    }
}

/// 캐릭터와 NPC 한 명의 호감도 기록 (저장, 서버 내부). 옛 저장본에는 없고 비어 있다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcAffinity {
    pub npc: String,
    /// 0~`AFFINITY_MAX`. 내려가지 않는다.
    pub value: u32,
    /// 다음 +1 까지 친 허수아비 타수.
    #[serde(default)]
    pub hits: u32,
    /// 하루 한도가 센 게임 날짜.
    #[serde(default)]
    pub day: u64,
    /// 그날 타격으로 얻은 호감도.
    #[serde(default)]
    pub hit_gain: u32,
    /// 그날 아르바이트로 얻은 호감도.
    #[serde(default)]
    pub job_gain: u32,
    /// 첫 대화 보너스를 이미 받았는가.
    #[serde(default)]
    pub talked: bool,
}

impl NpcAffinity {
    /// 값이 0 인 새 기록.
    pub fn new(npc: &str) -> NpcAffinity {
        NpcAffinity {
            npc: npc.to_owned(),
            value: 0,
            hits: 0,
            day: 0,
            hit_gain: 0,
            job_gain: 0,
            talked: false,
        }
    }

    /// 지금 구간.
    pub fn band(&self) -> AffinityBand {
        AffinityBand::of(self.value)
    }

    /// 새 게임 날짜면 하루 한도를 비운다.
    pub fn roll_day(&mut self, day: u64) {
        if self.day != day {
            self.day = day;
            self.hit_gain = 0;
            self.job_gain = 0;
        }
    }
}

/// 구간별 인사 대사 (시작 노드의 대사를 구간에 맞게 바꾼다). 서버가 고른 템플릿이고 AI 는 말투만 바꾼다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BondGreeting {
    pub band: AffinityBand,
    pub text: String,
}
