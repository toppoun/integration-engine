pub mod api;
pub mod cli;
pub mod config;
pub mod domain;
// Crate-private like the transport. Until the Todoist client (Phase 4C), only the tests call
// the decoding and conversion of Phase 4B.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the Todoist client from Phase 4C")
)]
pub(crate) mod providers;
pub mod security;
pub mod storage;
// Crate-private so only a provider can send an external access token. Nothing outside the
// tests uses it until the Todoist provider (Phase 4C); `serve` wires it in Phase 6.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the Todoist provider from Phase 4C")
)]
pub(crate) mod transport;
