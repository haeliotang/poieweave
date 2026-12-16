// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 slice: audit a lot-quality timeline against the qualities accepted by
//! the consuming process. Samples are chronological observations; rejected
//! samples are counted rather than silently ignored.

use poie_ontology::model::LotQuality;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub struct QualitySample {
    pub at_s: f64,
    pub resource: String,
    pub quality: LotQuality,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QualityAudit {
    pub required: Vec<LotQuality>,
    pub rejected_samples: Vec<(f64, String, LotQuality)>,
    pub accepted_samples: usize,
}

impl QualityAudit {
    pub fn all_accepted(&self) -> bool {
        self.rejected_samples.is_empty()
    }
}

pub fn audit_quality_samples(
    required: &BTreeSet<LotQuality>,
    samples: &[QualitySample],
) -> Result<QualityAudit, String> {
    if required.is_empty() {
        return Err("no accepted qualities declared".into());
    }
    let mut previous_time = f64::NEG_INFINITY;
    let mut rejected_samples = Vec::new();
    let mut accepted_samples = 0usize;
    for sample in samples {
        if !sample.at_s.is_finite() {
            return Err("non-finite sample time".into());
        }
        if sample.at_s < previous_time - 1e-9 {
            return Err(format!("quality samples out of order at {}", sample.at_s));
        }
        previous_time = sample.at_s;
        if required.contains(&sample.quality) {
            accepted_samples += 1;
        } else {
            rejected_samples.push((sample.at_s, sample.resource.clone(), sample.quality));
        }
    }
    Ok(QualityAudit { required: required.iter().copied().collect(), rejected_samples, accepted_samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_timeline_passes() {
        let required = BTreeSet::from([LotQuality::Accepted]);
        let samples = vec![
            QualitySample { at_s: 0.0, resource: "ore".into(), quality: LotQuality::Accepted },
            QualitySample { at_s: 5.0, resource: "phase-2".into(), quality: LotQuality::Accepted },
        ];
        let audit = audit_quality_samples(&required, &samples).expect("audit");
        assert!(audit.all_accepted());
        assert_eq!(audit.accepted_samples, 2);
    }

    #[test]
    fn rejected_samples_are_counted_and_bad_order_is_rejected() {
        let required = BTreeSet::from([LotQuality::Accepted]);
        let samples = vec![
            QualitySample { at_s: 5.0, resource: "ore".into(), quality: LotQuality::Accepted },
            QualitySample { at_s: 10.0, resource: "ore".into(), quality: LotQuality::Quarantined },
        ];
        let audit = audit_quality_samples(&required, &samples).expect("audit");
        assert!(!audit.all_accepted());
        assert_eq!(audit.rejected_samples.len(), 1);
        assert_eq!(audit.rejected_samples[0].2, LotQuality::Quarantined);
        let out_of_order = vec![
            QualitySample { at_s: 10.0, resource: "ore".into(), quality: LotQuality::Accepted },
            QualitySample { at_s: 5.0, resource: "ore".into(), quality: LotQuality::Accepted },
        ];
        assert!(audit_quality_samples(&required, &out_of_order).is_err());
        assert!(audit_quality_samples(&BTreeSet::new(), &samples).is_err());
    }
}
