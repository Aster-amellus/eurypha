//! Posterior solvers for Eurypha.
#![forbid(unsafe_code)]

#[derive(Debug, Clone, PartialEq)]
pub struct GridPosteriorSummary {
    pub grid_diopters: Vec<f64>,
    pub probabilities: Vec<f64>,
    pub estimate_map_diopters: f64,
    pub estimate_mean_diopters: f64,
    pub credible_interval_95_diopters: [f64; 2],
    pub posterior_entropy: f64,
    pub is_bimodal: bool,
}

pub fn solve_grid_posterior(
    grid_diopters: &[f64],
    log_weights: &[f64],
) -> Result<GridPosteriorSummary, String> {
    if grid_diopters.is_empty() || grid_diopters.len() != log_weights.len() {
        return Err("grid and log weight lengths must match and be non-empty".to_string());
    }

    let max_log_weight = log_weights
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let mut probabilities: Vec<f64> = log_weights
        .iter()
        .map(|weight| (weight - max_log_weight).exp())
        .collect();
    let sum = probabilities.iter().sum::<f64>();
    if !(sum.is_finite() && sum > 0.0) {
        return Err("posterior normalization failed".to_string());
    }
    for probability in &mut probabilities {
        *probability /= sum;
    }

    let (map_index, map_probability) = probabilities
        .iter()
        .copied()
        .enumerate()
        .max_by(|(_, left), (_, right)| left.total_cmp(right))
        .expect("non-empty posterior");
    let estimate_map_diopters = grid_diopters[map_index];
    let estimate_mean_diopters = grid_diopters
        .iter()
        .zip(probabilities.iter())
        .map(|(grid, probability)| grid * probability)
        .sum();
    let credible_interval_95_diopters =
        credible_interval_from_probabilities(grid_diopters, &probabilities, 0.025, 0.975);
    let posterior_entropy = probabilities
        .iter()
        .filter(|probability| **probability > 0.0)
        .map(|probability| -probability * probability.log2())
        .sum();

    Ok(GridPosteriorSummary {
        grid_diopters: grid_diopters.to_vec(),
        probabilities: probabilities.clone(),
        estimate_map_diopters,
        estimate_mean_diopters,
        credible_interval_95_diopters,
        posterior_entropy,
        is_bimodal: detect_bimodal(&probabilities, map_probability),
    })
}

fn credible_interval_from_probabilities(
    grid_diopters: &[f64],
    probabilities: &[f64],
    lower_quantile: f64,
    upper_quantile: f64,
) -> [f64; 2] {
    let mut cumulative = 0.0;
    let mut lower = grid_diopters[0];
    let mut upper = *grid_diopters.last().unwrap_or(&grid_diopters[0]);

    for (grid, probability) in grid_diopters.iter().zip(probabilities.iter()) {
        cumulative += probability;
        if cumulative >= lower_quantile && lower == grid_diopters[0] {
            lower = *grid;
        }
        if cumulative >= upper_quantile {
            upper = *grid;
            break;
        }
    }

    [lower, upper]
}

fn detect_bimodal(probabilities: &[f64], global_peak: f64) -> bool {
    let mut peaks = Vec::new();
    for index in 0..probabilities.len() {
        let current = probabilities[index];
        let left = index.checked_sub(1).map(|left| probabilities[left]);
        let right = probabilities.get(index + 1).copied();

        let is_peak =
            left.is_none_or(|left| current >= left) && right.is_none_or(|right| current >= right);
        if is_peak && current >= global_peak * 0.35 {
            peaks.push(index);
        }
    }

    peaks.windows(2).any(|window| window[1] >= window[0] + 4)
}

#[cfg(test)]
mod tests {
    use super::solve_grid_posterior;

    #[test]
    fn computes_weighted_summary() {
        let grid = [-2.5, -2.25, -2.0, -1.75, -1.5];
        let log_weights = [-4.0, -1.0, 0.0, -1.0, -4.0];
        let summary = solve_grid_posterior(&grid, &log_weights).expect("posterior");
        assert_eq!(summary.estimate_map_diopters, -2.0);
        assert!(summary.estimate_mean_diopters < -1.9);
        assert!(summary.credible_interval_95_diopters[0] <= -2.0);
        assert!(summary.credible_interval_95_diopters[1] >= -1.75);
    }

    #[test]
    fn flags_bimodal_posterior() {
        let grid = [-4.0, -3.75, -3.5, -3.25, -3.0, -2.75, -2.5, -2.25, -2.0];
        let log_weights = [0.0, -0.1, -1.0, -3.0, -5.0, -3.0, -1.0, -0.1, 0.0];
        let summary = solve_grid_posterior(&grid, &log_weights).expect("posterior");
        assert!(summary.is_bimodal);
    }
}
