//! Skills Library의 순수 로직이에요. OS·Tauri에 의존하지 않아서 단위 테스트로 검증해요.
//!
//! - [`skill`] — SKILL.md 머리말·본문 읽고 쓰기
//! - [`validate`] — 스킬 규칙 검사 (이름·설명 길이, 태그 …)
//! - [`library`] — 라이브러리 폴더 (만들기·저장·이름 바꾸기·가져오기)
//! - [`targets`] — 설치 위치 (Claude Code, Codex, 프로젝트)
//! - [`sync`] — 설치 기록과 동기화 상태
//! - [`ops`] — 설치·업데이트·제거·가져오기
//! - [`cleanup`] — 정리: 버전 통일, 예전 위치 옮기기
//! - [`snapshot`] — 화면에 보낼 전체 상태
//! - [`settings`] — 설정 스키마·검증·마이그레이션
//! - [`zipio`] — Claude 앱용 ZIP 내보내기·가져오기
//! - [`github`] — GitHub 저장소·폴더 URL에서 스킬 가져오기
//! - [`share`] — 공유 코드·링크로 라이브러리 주고받기 (ZIP 묶기·코드 읽기)
//! - [`backup`] — JSON 백업 내보내기·읽기 (비밀값·경로 가리기, 체크섬, 충돌)
//! - [`diff`] — 라이브러리 원본과 설치본 비교
//! - [`health`] — 스킬 건강 리포트: 컨텍스트 고정비(추정)·실제 발동 횟수·오래 안 쓴 스킬 보관
//! - [`security`] — 설치 전 보안 검사 (mcp-firewall의 6대 엔진·62개 룰을 Rust로 옮긴 것)
//! - [`i18n`] — 영어·한국어 메시지

#[macro_use]
pub mod i18n;
pub mod atomic;
pub mod backup;
pub mod diff;
pub mod github;
pub mod cleanup;
pub mod fsutil;
pub mod health;
pub mod library;
pub mod ops;
pub mod security;
pub mod settings;
pub mod share;
pub mod skill;
pub mod snapshot;
pub mod sync;
pub mod targets;
pub mod validate;
pub mod zipio;
