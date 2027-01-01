// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-III successor kernel (`poie.iccr3-world/1`).
//!
//! One world is owned by exactly one [`kernel::World`]; every state change is
//! a journalled [`kernel::Command`]. The certificate-frozen legacy engine in
//! `poie-viability` is untouched and never shares state with this kernel.
//! Contract: `audit/iccr3/MODEL-SPEC.md`.

pub mod campaign;
pub mod discover;
pub mod evolve;
pub mod experiments;
pub mod federation;
pub mod fuzz;
pub mod goals;
pub mod index;
pub mod invariants;
pub mod kernel;
pub mod network;
pub mod planner;
pub mod plant;
pub mod rate;
pub mod renewal;
pub mod scale;
pub mod seeds;
pub mod spec;
pub mod store;
pub mod sustain;
pub mod trial;
pub mod worlds;
