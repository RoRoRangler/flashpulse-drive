//! Pure storage health scoring, factory age/dielectric degradation, thermal estimation,
//! and Arrhenius charge-retention physics math.
//!
//! Extracted from OS/hardware command modules so every boundary (`0..=100` score bounds,
//! `saturating_*` integer arithmetic, non-finite `NaN`/`±Inf` sanitization, and physical
//! monotonicity) can be checked by `#[cfg(kani)]`, `Miri`, and `proptest`.

/// Hardware SMART health state passed into composite scoring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveSmartState {
    Passed,
    Warning,
    Failed,
    Unknown,
}

/// Output of pure Arrhenius tunnel-oxide retention modeling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrheniusMetrics {
    pub clamped_temp_c: f64,
    pub activation_energy_ev: f64,
    pub acceleration_factor: f64,
    pub wear_penalty: f64,
    pub estimated_retention_years: f64,
    pub estimated_retention_days: f64,
}

/// Compute a total, overflow-safe composite drive health score bounded strictly within `0..=100`.
///
/// Uses `saturating_mul` in `i64` space prior to `.min(...)` clamping so extreme vendor SMART
/// sector counters (`> i32::MAX / 5`) can never overflow or wrap negative during scoring.
pub fn calculate_health_score(
    smart_state: DriveSmartState,
    percentage_used: Option<u8>,
    available_spare: Option<u8>,
    reallocated_sectors: Option<i64>,
    pending_sectors: Option<i64>,
    temperature_celsius: Option<u8>,
    critical_warning: u64,
) -> u8 {
    if matches!(smart_state, DriveSmartState::Failed) {
        return 0;
    }
    if critical_warning & 0x0C != 0 {
        return 5; // Media read-only or reliability degraded
    }

    let mut score = 100i32;

    if let Some(pct_used) = percentage_used {
        score -= (pct_used as i32 / 5).min(40);
    }

    if let Some(spare) = available_spare {
        if spare < 10 {
            score -= 30;
        } else if spare < 25 {
            score -= 15;
        } else if spare < 50 {
            score -= 5;
        }
    }

    if let Some(relo) = reallocated_sectors {
        if relo > 0 {
            score -= relo.saturating_mul(5).min(40) as i32;
        }
    }

    if let Some(pend) = pending_sectors {
        if pend > 0 {
            score -= pend.saturating_mul(3).min(20) as i32;
        }
    }

    if let Some(temp) = temperature_celsius {
        if temp > 70 {
            score -= 20;
        } else if temp > 60 {
            score -= 10;
        } else if temp > 55 {
            score -= 5;
        }
    }

    score.clamp(0, 100) as u8
}

/// Deterministic factory calendar age (years), expected room-temp retention (years),
/// and remaining tunnel-oxide fatigue score (`30..=99`).
///
/// Returns `None` when calendar fields fall outside sane manufacture/clock bounds.
pub fn calculate_factory_age_and_dielectric_at(
    mfg_year: i32,
    mfg_month: i32,
    current_year: i32,
    current_month: i32,
) -> Option<(f32, f32, u8)> {
    if !(1990..=2100).contains(&mfg_year)
        || !(1..=12).contains(&mfg_month)
        || !(1990..=2100).contains(&current_year)
        || !(1..=12).contains(&current_month)
    {
        return None;
    }

    let card_year = mfg_year as f64 + (mfg_month as f64 / 12.0);
    let current_decimal = current_year as f64 + (current_month as f64 / 12.0);
    let age_years = (current_decimal - card_year).max(0.0) as f32;
    let expected_retention_years = (5.0 - (age_years * 0.35)).max(0.5);
    let fatigue = (100.0 - (age_years as f64 * 3.5)).clamp(30.0, 99.0) as u8;
    Some((age_years, expected_retention_years, fatigue))
}

/// Compute Arrhenius dielectric charge-leakage acceleration and P/E cycling retention impact.
///
/// Sanitizes non-finite inputs (`NaN` / `±Inf` -> `25.0` °C) and clamps operating temperatures to
/// `-40.0..=150.0` °C so exponential scaling always produces finite positive outputs.
pub fn compute_arrhenius_metrics(
    ambient_temp_c: f64,
    pe_cycles: u32,
    rated_pe: u32,
) -> ArrheniusMetrics {
    let sanitized_temp = if ambient_temp_c.is_finite() {
        ambient_temp_c.clamp(-40.0, 150.0)
    } else {
        25.0
    };

    let ea_ev = 1.1;
    let kb = 8.617333262145e-5;
    let t_ref_k = 25.0 + 273.15;
    let t_target_k = (sanitized_temp + 273.15).max(233.15);

    let exponent = (ea_ev / kb) * (1.0 / t_ref_k - 1.0 / t_target_k);
    let af = exponent.exp();

    let baseline_retention_years = 10.0;
    let wear_ratio = (pe_cycles as f64 / (rated_pe.max(1) as f64)).min(2.5);
    let wear_penalty = 1.0 + 9.0 * wear_ratio.powf(1.8);

    let effective_retention_years = (baseline_retention_years / (af * wear_penalty)).max(0.01);
    let effective_retention_days = effective_retention_years * 365.25;

    ArrheniusMetrics {
        clamped_temp_c: sanitized_temp,
        activation_energy_ev: ea_ev,
        acceleration_factor: af,
        wear_penalty,
        estimated_retention_years: effective_retention_years,
        estimated_retention_days: effective_retention_days,
    }
}

/// Pure saturation-safe estimator for flash die temperature (`(estimated_c, active_delta_c)`).
pub fn estimate_thermal_celsius(
    chassis_base: u8,
    is_sd_card: bool,
    is_usb: bool,
    active_transfer_mb_s: f64,
) -> (u8, u8) {
    let base_temp = if is_sd_card {
        chassis_base.saturating_add(2).max(30)
    } else if is_usb {
        23u8.saturating_add(7)
    } else {
        chassis_base
    };

    let speed = if active_transfer_mb_s.is_finite() && active_transfer_mb_s > 0.0 {
        active_transfer_mb_s
    } else {
        0.0
    };

    let delta = if speed > 40.0 {
        16
    } else if speed > 15.0 {
        10
    } else if speed > 1.0 {
        5
    } else {
        1
    };

    (base_temp.saturating_add(delta), delta)
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_health_score_total_and_bounded() {
        let state_code: u8 = kani::any();
        let smart_state = match state_code % 4 {
            0 => DriveSmartState::Passed,
            1 => DriveSmartState::Warning,
            2 => DriveSmartState::Failed,
            _ => DriveSmartState::Unknown,
        };
        let pct: Option<u8> = if kani::any() { Some(kani::any()) } else { None };
        let spare: Option<u8> = if kani::any() { Some(kani::any()) } else { None };
        let relo: Option<i64> = if kani::any() { Some(kani::any()) } else { None };
        let pend: Option<i64> = if kani::any() { Some(kani::any()) } else { None };
        let temp: Option<u8> = if kani::any() { Some(kani::any()) } else { None };
        let crit: u64 = kani::any();

        let score = calculate_health_score(smart_state, pct, spare, relo, pend, temp, crit);
        assert!(score <= 100);
        if matches!(smart_state, DriveSmartState::Failed) {
            assert_eq!(score, 0);
        } else if crit & 0x0C != 0 {
            assert_eq!(score, 5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_health_score_guards_extreme_reallocated_sectors() {
        // Previously `(i64::MAX as i32) * 5` wrapped or overflowed before `.min(40)`.
        let score = calculate_health_score(
            DriveSmartState::Passed,
            Some(0),
            Some(100),
            Some(i64::MAX),
            Some(i64::MAX),
            Some(35),
            0,
        );
        assert_eq!(score, 40);
        assert_eq!(
            calculate_health_score(
                DriveSmartState::Failed,
                Some(0),
                Some(100),
                Some(0),
                Some(0),
                Some(35),
                0
            ),
            0
        );
    }

    #[test]
    fn test_arrhenius_sanitizes_non_finite_and_zero_rated_pe() {
        for weird in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = compute_arrhenius_metrics(weird, 100, 0);
            assert_eq!(m.clamped_temp_c, 25.0);
            assert!(m.acceleration_factor.is_finite() && m.acceleration_factor > 0.0);
            assert!(m.estimated_retention_years.is_finite() && m.estimated_retention_years >= 0.01);
            assert!(m.estimated_retention_days.is_finite() && m.estimated_retention_days > 0.0);
        }
    }

    proptest! {
        #[test]
        fn prop_health_score_bounded(
            s in 0u8..4,
            pct in proptest::option::of(any::<u8>()),
            spare in proptest::option::of(any::<u8>()),
            relo in proptest::option::of(any::<i64>()),
            pend in proptest::option::of(any::<i64>()),
            temp in proptest::option::of(any::<u8>()),
            crit in any::<u64>(),
        ) {
            let state = match s {
                0 => DriveSmartState::Passed,
                1 => DriveSmartState::Warning,
                2 => DriveSmartState::Failed,
                _ => DriveSmartState::Unknown,
            };
            let score = calculate_health_score(state, pct, spare, relo, pend, temp, crit);
            prop_assert!(score <= 100);
        }

        #[test]
        fn prop_arrhenius_monotonic_and_finite(
            t1 in -60.0f64..180.0,
            t2 in -60.0f64..180.0,
            c1 in 0u32..50000,
            c2 in 0u32..50000,
            rated in 0u32..20000,
        ) {
            let (t_lo, t_hi) = if t1 <= t2 { (t1, t2) } else { (t2, t1) };
            let (c_lo, c_hi) = if c1 <= c2 { (c1, c2) } else { (c2, c1) };
            let m_cool_fresh = compute_arrhenius_metrics(t_lo, c_lo, rated);
            let m_hot_worn = compute_arrhenius_metrics(t_hi, c_hi, rated);
            prop_assert!(m_cool_fresh.estimated_retention_years.is_finite());
            prop_assert!(m_hot_worn.estimated_retention_years.is_finite());
            prop_assert!(m_hot_worn.estimated_retention_years <= m_cool_fresh.estimated_retention_years + 1e-12);
        }

        #[test]
        fn prop_factory_age_dielectric_bounds(
            mfg_y in 1950i32..2150,
            mfg_m in -2i32..16,
            cur_y in 1950i32..2150,
            cur_m in -2i32..16,
        ) {
            let res = calculate_factory_age_and_dielectric_at(mfg_y, mfg_m, cur_y, cur_m);
            let valid = (1990..=2100).contains(&mfg_y)
                && (1..=12).contains(&mfg_m)
                && (1990..=2100).contains(&cur_y)
                && (1..=12).contains(&cur_m);
            prop_assert_eq!(res.is_some(), valid);
            if let Some((age, ret, fatigue)) = res {
                prop_assert!(age.is_finite() && age >= 0.0);
                prop_assert!(ret.is_finite() && ret >= 0.5);
                prop_assert!((30..=99).contains(&fatigue));
            }
        }

        #[test]
        fn prop_thermal_estimate_saturating_and_nan_safe(
            chassis in any::<u8>(),
            is_sd in any::<bool>(),
            is_usb in any::<bool>(),
            mb_s in prop::num::f64::ANY,
        ) {
            let (est, delta) = estimate_thermal_celsius(chassis, is_sd, is_usb, mb_s);
            prop_assert!(matches!(delta, 1 | 5 | 10 | 16));
            prop_assert!(est >= delta);
        }
    }
}
