//! 캐릭터 한 명의 개인 상태 묶음 (D-185). 활성 캐릭터의 값은 `WorldState` 의 평평한 필드에 있고,
//! 나머지는 `Personal` 로 접혀 `Roster` 에 보관된다. 활성을 바꾸는 일은 필드 교환(`swap_with`) 한 번이다.
//!
//! 개인 필드 목록은 `world_state!` 호출(`types.rs`) 한 곳에만 있다. 이 매크로가 그 목록에서 `WorldState`·`Personal`·
//! 저장용 빌린 모습 `PersonalRef`·`blank`·`of`·`swap_with`·`personal_ref` 를 함께 만들므로, 필드를 더하거나 지울 때
//! 고칠 곳은 그 목록뿐이다 (저장 문서 `CharacterDoc` 만 영속 계약이라 따로 적는다).

/// `WorldState` 와 그 개인 부분 `Personal` 을 만든다.
///
/// - `shared { … }`: 월드 공유 필드 (`WorldState` 에만 있다).
/// - `personal blank(캐릭터, 시각) { 필드: 타입 = 기본값 }`: 개인 필드. 기본값은 `blank` 의 인자 이름을 쓸 수 있다.
macro_rules! world_state {
    (
        $(#[$meta:meta])*
        pub struct WorldState {
            shared {
                $( $(#[$smeta:meta])* pub $sfield:ident: $sty:ty, )*
            }
            personal blank($character:ident: $cty:ty, $now:ident: $nty:ty) {
                $( $(#[$pmeta:meta])* pub $pfield:ident: $pty:ty = $pdefault:expr, )*
            }
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug)]
        pub struct WorldState {
            $( $(#[$smeta])* pub $sfield: $sty, )*
            $( $(#[$pmeta])* pub $pfield: $pty, )*
        }

        /// 월드 공유가 아닌 개인 상태 전부 (`WorldState` 의 개인 필드와 같은 목록).
        #[derive(Debug)]
        pub struct Personal {
            $( pub $pfield: $pty, )*
        }

        /// 개인 상태의 빌린 모습: 활성 캐릭터(`WorldState`)와 접힌 캐릭터(`Personal`)가 같은 저장 코드를 쓴다.
        #[derive(Debug, Clone, Copy)]
        pub struct PersonalRef<'a> {
            $( pub $pfield: &'a $pty, )*
        }

        impl Personal {
            /// 막 시작한 캐릭터의 빈 개인 상태 (기록·장부 없음). 저장본·시작 데이터가 그 위에 값을 써 넣는다.
            pub fn blank($character: $cty, $now: $nty) -> Personal {
                Personal { $( $pfield: $pdefault, )* }
            }

            /// 상태에서 개인 부분만 가져온다 (공유 부분은 버린다). 새 캐릭터를 `initial_state` 로 만든 시작 상태에서 뜰 때 쓴다.
            pub fn of(state: WorldState) -> Personal {
                let WorldState { $( $pfield, )* .. } = state;
                Personal { $( $pfield, )* }
            }

            /// 상태의 개인 필드와 값을 맞바꾼다 (한 번 부르면 활성이 바뀌고, 다시 부르면 되돌아온다).
            pub fn swap_with(&mut self, state: &mut WorldState) {
                $( ::std::mem::swap(&mut self.$pfield, &mut state.$pfield); )*
            }

            /// 접힌 캐릭터의 빌린 모습.
            pub fn as_ref(&self) -> PersonalRef<'_> {
                PersonalRef { $( $pfield: &self.$pfield, )* }
            }
        }

        impl WorldState {
            /// 활성 캐릭터의 빌린 모습.
            pub fn personal_ref(&self) -> PersonalRef<'_> {
                PersonalRef { $( $pfield: &self.$pfield, )* }
            }
        }
    };
}

pub(crate) use world_state;
