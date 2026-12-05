// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discrete belief-state estimation and greedy observation selection for
//! partially observable asset status. Planning-time model only.

#[derive(Clone, Debug, PartialEq)]
pub struct Belief {
    pub hypotheses: Vec<String>,
    pub probabilities: Vec<f64>,
}

impl Belief {
    pub fn uniform(hypotheses: Vec<String>) -> Result<Self, String> {
        if hypotheses.is_empty() {
            return Err("empty hypothesis set".into());
        }
        let probability = 1.0 / hypotheses.len() as f64;
        Ok(Self { probabilities: vec![probability; hypotheses.len()], hypotheses })
    }

    pub fn entropy(&self) -> f64 {
        self.probabilities
            .iter()
            .filter(|probability| **probability > 0.0)
            .map(|probability| -probability * probability.log2())
            .sum()
    }
}

/// Bayes update with per-hypothesis observation likelihoods.
pub fn observe(prior: &Belief, likelihoods: &[f64]) -> Result<Belief, String> {
    if likelihoods.len() != prior.probabilities.len() {
        return Err("likelihood length mismatch".into());
    }
    let joint: Vec<f64> = prior.probabilities.iter().zip(likelihoods).map(|(p, l)| p * l).collect();
    let evidence: f64 = joint.iter().sum();
    if evidence <= 0.0 {
        return Err("zero evidence".into());
    }
    Ok(Belief {
        hypotheses: prior.hypotheses.clone(),
        probabilities: joint.into_iter().map(|value| value / evidence).collect(),
    })
}

/// Greedy observation selection: the observation with the lowest expected
/// posterior entropy. Candidates are (label, likelihoods per hypothesis).
pub fn choose_observation(prior: &Belief, candidates: &[(String, Vec<f64>)]) -> Result<(String, f64), String> {
    let mut best: Option<(String, f64)> = None;
    for (label, likelihoods) in candidates {
        let posterior = observe(prior, likelihoods)?;
        let entropy = posterior.entropy();
        match &best {
            Some((_, current)) if *current <= entropy => {}
            _ => best = Some((label.clone(), entropy)),
        }
    }
    best.ok_or_else(|| "no observation candidates".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn prior() -> Belief {
        Belief { hypotheses: vec!["available".into(), "failed".into()], probabilities: vec![0.5, 0.5] }
    }
    #[test]
    fn bayes_update_normalizes() {
        let posterior = observe(&prior(), &[0.9, 0.1]).unwrap();
        assert!((posterior.probabilities.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(posterior.probabilities[0] > posterior.probabilities[1]);
        assert!(posterior.entropy() < prior().entropy());
    }
    #[test]
    fn zero_evidence_is_rejected() {
        assert!(observe(&prior(), &[0.0, 0.0]).is_err());
    }
    #[test]
    fn greedy_picks_most_informative_observation() {
        let candidates = vec![("weak".to_string(), vec![0.6, 0.4]), ("strong".to_string(), vec![0.99, 0.01])];
        let (label, _) = choose_observation(&prior(), &candidates).unwrap();
        assert_eq!(label, "strong");
    }
}
