// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Explicit accounting decomposition for electric energy. This is an
//! arithmetic model; engine ledger reconciliation is not established.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnergyLedger {
    pub generated_j: f64,
    pub load_j: f64,
    pub curtailed_j: f64,
    pub process_j: f64,
}

impl EnergyLedger {
    pub fn net_j(&self) -> f64 {
        self.generated_j - self.load_j - self.curtailed_j - self.process_j
    }

    pub fn is_nonnegative(&self) -> bool {
        self.generated_j >= 0.0 && self.load_j >= 0.0 && self.curtailed_j >= 0.0 && self.process_j >= 0.0
    }
}

/// Checks `after == before + net` within `tolerance_j`. Returns the residual.
pub fn reconcile(before_j: f64, after_j: f64, ledger: &EnergyLedger, tolerance_j: f64) -> Result<(), f64> {
    let residual = after_j - before_j - ledger.net_j();
    if residual.abs() <= tolerance_j {
        Ok(())
    } else {
        Err(residual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn balanced_ledger_reconciles() {
        let ledger = EnergyLedger { generated_j: 1000.0, load_j: 200.0, curtailed_j: 100.0, process_j: 300.0 };
        assert_eq!(ledger.net_j(), 400.0);
        assert!(reconcile(500.0, 900.0, &ledger, 1e-9).is_ok());
    }
    #[test]
    fn residual_is_reported() {
        let ledger = EnergyLedger { generated_j: 100.0, load_j: 10.0, curtailed_j: 0.0, process_j: 0.0 };
        let residual = reconcile(0.0, 50.0, &ledger, 1e-9).unwrap_err();
        assert!((residual + 40.0).abs() < 1e-9);
    }
    #[test]
    fn negative_components_are_rejected() {
        let ledger = EnergyLedger { generated_j: -1.0, ..Default::default() };
        assert!(!ledger.is_nonnegative());
    }
}
