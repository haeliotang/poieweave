// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Re-export of the ontology identity contract so ICCR and canonical execution
//! share one token definition.

pub use poie_ontology::identity::{IdentityToken, IdentityVerifier};
pub use poie_viability::mac::{hmac_sha256, install_identity_mac};
