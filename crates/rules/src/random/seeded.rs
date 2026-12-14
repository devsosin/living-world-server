//! 시드 고정 난수원 (SplitMix64). 같은 시드는 항상 같은 수열을 만든다.

use super::source::RandomSource;

const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_A: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_B: u64 = 0x94D0_49BB_1331_11EB;

/// 시드로 재현되는 난수원.
#[derive(Debug, Clone)]
pub struct SeededRandom {
    state: u64,
}

impl SeededRandom {
    /// 시드에서 난수원을 만든다.
    pub fn new(seed: u64) -> SeededRandom {
        SeededRandom { state: seed }
    }

    /// 내부 상태 (영속용): `from_state` 로 같은 수열을 이어 간다.
    pub fn state(&self) -> u64 {
        self.state
    }

    /// `state` 로 저장한 상태에서 이어 간다.
    pub fn from_state(state: u64) -> SeededRandom {
        SeededRandom { state }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GAMMA);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(MIX_A);
        z = (z ^ (z >> 27)).wrapping_mul(MIX_B);
        z ^ (z >> 31)
    }
}

impl RandomSource for SeededRandom {
    fn next_unit(&mut self) -> f64 {
        // 상위 53비트를 [0,1) 로.
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}
