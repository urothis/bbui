//! Optional, host-clocked source scenario sampler. No UI system ticks this at idle.

use super::{MAX_SYNC_HISTORY, SyncChannel, SyncError, SyncModel, SyncState};
use crate::EvaTone;

const STEP: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncScenario {
    Locked,
    Drifting,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncAlertLevel {
    Standby,
    Contact,
    Critical,
    Berserk,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncPreset {
    pub channels: Vec<SyncScenarioChannel>,
    pub scenario: SyncScenario,
    pub threshold_degrees: f32,
    pub duration_seconds: f64,
}

/// The four documented source scenarios with their six channel parameters.
pub fn sync_preset(level: SyncAlertLevel) -> SyncPreset {
    const DRIFT_STANDBY: [f32; 6] = [6.0, -9.0, 14.0, -5.0, 11.0, -8.0];
    const AMPLITUDES: [f32; 6] = [1.0, 0.94, 0.97, 0.9, 0.96, 0.92];
    const FREQUENCY_SKEW: [f32; 6] = [0.0, 0.01, -0.015, 0.02, -0.01, 0.015];
    let (targets, drifts, noise, scenario, duration_seconds) = match level {
        SyncAlertLevel::Standby => (
            [6.0, -9.0, 14.0, -7.0, 11.0, 8.0],
            DRIFT_STANDBY,
            0.9,
            SyncScenario::Locked,
            6.0,
        ),
        SyncAlertLevel::Contact => (
            [5.0, -9.0, 21.0, -12.0, 17.0, 7.0],
            DRIFT_STANDBY,
            1.2,
            SyncScenario::Drifting,
            6.0,
        ),
        SyncAlertLevel::Critical => (
            [9.0, -17.0, 47.0, -24.0, 36.0, 13.0],
            [8.0, -12.0, 18.0, -7.0, 15.0, -10.0],
            1.6,
            SyncScenario::Drifting,
            6.0,
        ),
        SyncAlertLevel::Berserk => (
            [58.0, -84.0, 126.0, -42.0, 104.0, -146.0],
            [14.0, -22.0, 31.0, -9.0, 26.0, -18.0],
            3.0,
            SyncScenario::Lost,
            3.0,
        ),
    };
    let channels = (0..6)
        .map(|index| {
            let mut channel = SyncScenarioChannel::new(
                format!("l{}", index + 1),
                format!("LINK {:02}", index + 1),
                EvaTone::Live,
            );
            channel.target_degrees = targets[index];
            channel.drift_degrees_per_second = drifts[index];
            channel.noise_degrees = noise;
            channel.frequency_hz = Some(1.0 + FREQUENCY_SKEW[index]);
            channel.amplitude = AMPLITUDES[index];
            channel
        })
        .collect();
    SyncPreset {
        channels,
        scenario,
        threshold_degrees: 30.0,
        duration_seconds,
    }
}

impl SyncScenario {
    fn levels(self) -> (f64, f64) {
        match self {
            Self::Locked => (0.0, 0.0),
            Self::Drifting => (1.0, 0.0),
            Self::Lost => (1.0, 1.0),
        }
    }
}

/// Published model inputs, independent of a UI tree or frame scheduler.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncScenarioChannel {
    pub id: String,
    pub label: String,
    pub phase_degrees: f32,
    pub target_degrees: f32,
    pub drift_degrees_per_second: f32,
    pub noise_degrees: f32,
    pub frequency_hz: Option<f32>,
    pub amplitude: f32,
    pub tone: EvaTone,
}

impl SyncScenarioChannel {
    pub fn new(id: impl Into<String>, label: impl Into<String>, tone: EvaTone) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            phase_degrees: 0.0,
            target_degrees: 0.0,
            drift_degrees_per_second: 0.0,
            noise_degrees: 1.2,
            frequency_hz: None,
            amplitude: 1.0,
            tone,
        }
    }
}

#[derive(Debug, Clone)]
struct Segment {
    started_at: f64,
    duration: f64,
    spread_from: f64,
    spread_to: f64,
    loss_from: f64,
    loss_to: f64,
    slip_at_start: Vec<f64>,
}

/// The host calls `sample` only when it wants a new snapshot. Scenario changes
/// continue from the current curve, and the returned model reuses its buffers.
#[derive(Debug, Clone)]
pub struct SyncScenarioSampler {
    channels: Vec<SyncScenarioChannel>,
    model: SyncModel,
    scenario: SyncScenario,
    segment: Segment,
    last_history_at: f64,
    states: Vec<SyncState>,
    spread: f32,
    controlled: Option<Vec<f32>>,
}

impl SyncScenarioSampler {
    pub fn new(
        channels: Vec<SyncScenarioChannel>,
        scenario: SyncScenario,
        started_at_seconds: f64,
        threshold_degrees: f32,
        range_degrees: f32,
        reference_hz: f32,
        history_seconds: f32,
    ) -> Result<Self, SyncError> {
        if !history_seconds.is_finite()
            || f64::from(history_seconds) > MAX_SYNC_HISTORY as f64 * STEP
        {
            return Err(SyncError::InvalidHistory);
        }
        if !started_at_seconds.is_finite()
            || channels.iter().any(|channel| {
                [
                    channel.phase_degrees,
                    channel.target_degrees,
                    channel.drift_degrees_per_second,
                    channel.noise_degrees,
                    channel.amplitude,
                ]
                .iter()
                .any(|value| !value.is_finite())
                    || channel.noise_degrees < 0.0
            })
        {
            return Err(SyncError::InvalidChannel);
        }
        let count = channels.len();
        let history_len =
            ((f64::from(history_seconds) / STEP).round() as usize).clamp(8, MAX_SYNC_HISTORY);
        let model_channels = channels
            .iter()
            .map(|channel| {
                let mut result = SyncChannel::new(
                    channel.id.clone(),
                    channel.label.clone(),
                    0.0,
                    vec![0.0; history_len],
                    channel.tone,
                );
                result.frequency_hz = channel.frequency_hz;
                result.amplitude = channel.amplitude;
                result.noise_degrees = channel.noise_degrees;
                result
            })
            .collect();
        let model = SyncModel::new(
            model_channels,
            threshold_degrees,
            range_degrees,
            reference_hz,
            history_seconds,
        )?;
        let (spread, loss) = scenario.levels();
        let mut sampler = Self {
            channels,
            model,
            scenario,
            segment: Segment {
                started_at: started_at_seconds,
                duration: 0.0,
                spread_from: spread,
                spread_to: spread,
                loss_from: loss,
                loss_to: loss,
                slip_at_start: vec![0.0; count],
            },
            last_history_at: (started_at_seconds / STEP).floor() * STEP,
            states: vec![SyncState::Locked; count],
            spread: 1.0,
            controlled: None,
        };
        for index in 0..count {
            let len = sampler.model.channels[index].history_degrees.len();
            for sample in 0..len {
                let time = sampler.last_history_at - (len - 1 - sample) as f64 * STEP;
                sampler.model.channels[index].history_degrees[sample] =
                    sampler.offset_at(index, time);
            }
        }
        sampler.sample(started_at_seconds);
        Ok(sampler)
    }

    pub fn scenario(&self) -> SyncScenario {
        self.scenario
    }
    pub fn model(&self) -> &SyncModel {
        &self.model
    }

    pub fn set_spread(&mut self, spread: f32) -> Result<(), SyncError> {
        if !spread.is_finite() || spread < 0.0 {
            return Err(SyncError::InvalidLimits);
        }
        self.spread = spread;
        Ok(())
    }

    /// Exact host values override scenario motion and noise. Missing channels
    /// resolve to zero, as in the published controlled mode.
    pub fn set_controlled_offsets(
        &mut self,
        offsets: Option<&[(&str, f32)]>,
        now: f64,
    ) -> Result<(), SyncError> {
        if !now.is_finite() {
            return Err(SyncError::InvalidLimits);
        }
        let controlled = if let Some(offsets) = offsets {
            let mut values = vec![0.0; self.channels.len()];
            let mut seen = vec![false; self.channels.len()];
            for &(id, value) in offsets {
                if !value.is_finite() {
                    return Err(SyncError::InvalidChannel);
                }
                let Some(index) = self.channels.iter().position(|channel| channel.id == id) else {
                    return Err(SyncError::InvalidChannel);
                };
                if seen[index] {
                    return Err(SyncError::DuplicateId);
                }
                seen[index] = true;
                values[index] = value;
            }
            Some(values)
        } else {
            None
        };
        self.controlled = controlled;
        self.sample(now);
        Ok(())
    }

    /// Reduced motion makes the destination instantaneous, matching the source.
    pub fn set_scenario(
        &mut self,
        scenario: SyncScenario,
        now: f64,
        duration_seconds: f64,
        reduced_motion: bool,
    ) -> Result<(), SyncError> {
        if !now.is_finite() || !duration_seconds.is_finite() || duration_seconds < 0.0 {
            return Err(SyncError::InvalidLimits);
        }
        if scenario == self.scenario {
            return Ok(());
        }
        let (spread_from, loss_from, progress) = self.levels(now);
        let slip_at_start = self
            .channels
            .iter()
            .enumerate()
            .map(|(index, channel)| self.slip_at(index, channel, now, progress))
            .collect();
        let (spread_to, loss_to) = scenario.levels();
        self.segment = Segment {
            started_at: now,
            duration: if reduced_motion {
                0.0
            } else {
                duration_seconds
            },
            spread_from,
            spread_to,
            loss_from,
            loss_to,
            slip_at_start,
        };
        self.scenario = scenario;
        self.sample(now);
        Ok(())
    }

    /// Call with a host clock when visible and active; call once after a
    /// controlled value or scenario change even when motion is paused.
    pub fn sample(&mut self, now: f64) -> &SyncModel {
        if !now.is_finite() {
            return &self.model;
        }
        self.model.scope_loss = if self.controlled.is_some() {
            0.0
        } else {
            self.levels(now).1 as f32
        };
        self.model.scope_time_seconds = now;
        self.model.scope_controlled = self.controlled.is_some();
        let target = (now / STEP).floor() * STEP;
        let history_len = self.model.channels[0].history_degrees.len();
        let steps = (((target - self.last_history_at) / STEP).round() as isize).max(0) as usize;
        let steps = steps.min(history_len);
        let start = target - steps as f64 * STEP;
        for index in 0..self.channels.len() {
            if steps > 0 {
                let history = &mut self.model.channels[index].history_degrees;
                history.copy_within(steps.., 0);
                for step in 0..steps {
                    let time = start + (step + 1) as f64 * STEP;
                    let value = self.offset_at(index, time);
                    self.model.channels[index].history_degrees[history_len - steps + step] = value;
                }
            }
            let offset = self.offset_at(index, now);
            self.model.channels[index].offset_degrees = offset;
            let warn = self.model.threshold_degrees * 0.5;
            let limit = self.model.threshold_degrees;
            let hysteresis = (limit * 0.06).max(1.0);
            let abs = offset.abs();
            let state = match self.states[index] {
                SyncState::Lost if abs > limit - hysteresis => SyncState::Lost,
                SyncState::Lost if abs > warn => SyncState::Drifting,
                SyncState::Drifting if abs > limit => SyncState::Lost,
                SyncState::Drifting if abs < warn - hysteresis => SyncState::Locked,
                SyncState::Drifting => SyncState::Drifting,
                SyncState::Locked if abs > limit => SyncState::Lost,
                SyncState::Locked if abs > warn => SyncState::Drifting,
                _ => SyncState::Locked,
            };
            self.states[index] = state;
            self.model.channels[index].status = Some(state);
        }
        if steps > 0 {
            self.last_history_at = target;
        }
        &self.model
    }

    fn levels(&self, now: f64) -> (f64, f64, f64) {
        let u = if self.segment.duration > 0.0 {
            ((now - self.segment.started_at) / self.segment.duration).clamp(0.0, 1.0)
        } else if now >= self.segment.started_at {
            1.0
        } else {
            0.0
        };
        let e = u * u * (3.0 - 2.0 * u);
        (
            self.segment.spread_from + (self.segment.spread_to - self.segment.spread_from) * e,
            self.segment.loss_from + (self.segment.loss_to - self.segment.loss_from) * e,
            e,
        )
    }

    fn slip_at(&self, index: usize, channel: &SyncScenarioChannel, now: f64, e: f64) -> f64 {
        let initial = self.segment.slip_at_start[index];
        if self.segment.loss_to > 0.0 {
            let elapsed = (now - self.segment.started_at).max(0.0);
            let u = if self.segment.duration > 0.0 {
                (elapsed / self.segment.duration).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let integral = if self.segment.duration > 0.0 {
                self.segment.duration * (u * u * u - 0.5 * u * u * u * u)
                    + (elapsed - self.segment.duration).max(0.0)
            } else {
                elapsed
            };
            initial
                + f64::from(channel.drift_degrees_per_second)
                    * (self.segment.loss_from * elapsed
                        + (self.segment.loss_to - self.segment.loss_from) * integral)
        } else {
            initial * (1.0 - e)
        }
    }

    fn offset_at(&self, index: usize, now: f64) -> f32 {
        if let Some(controlled) = &self.controlled {
            return wrap_degrees(f64::from(controlled[index]));
        }
        let (spread, loss, progress) = self.levels(now);
        let channel = &self.channels[index];
        let jitter = f64::from(channel.noise_degrees)
            * (1.0 + 3.0 * loss)
            * (0.65 * value_noise(now * 0.7, index as u64 + 1)
                + 0.35 * value_noise(now * 5.0, index as u64 + 11));
        wrap_degrees(
            f64::from(channel.phase_degrees)
                + f64::from(self.spread)
                    * (spread * f64::from(channel.target_degrees)
                        + self.slip_at(index, channel, now, progress))
                + jitter,
        )
    }
}

fn wrap_degrees(value: f64) -> f32 {
    let wrapped = (value + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -180.0 {
        180.0
    } else {
        wrapped as f32
    }
}

fn value_noise(time: f64, seed: u64) -> f64 {
    smooth_value_noise(time, seed).0
}

/// Smooth noise and its derivative in noise-time units for retained curves.
pub(crate) fn smooth_value_noise(time: f64, seed: u64) -> (f64, f64) {
    let index = time.floor();
    let fraction = time - index;
    let hash = |index: i64| {
        let mut x = (index as u64) ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ (x >> 31)) >> 11) as f64 * (1.0 / (1_u64 << 53) as f64)
    };
    let a = hash(index as i64);
    let b = hash((index as i64).wrapping_add(1));
    let delta = b - a;
    let eased = fraction * fraction * (3.0 - 2.0 * fraction);
    (
        2.0 * (a + delta * eased) - 1.0,
        2.0 * delta * 6.0 * fraction * (1.0 - fraction),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sampler() -> SyncScenarioSampler {
        let mut channel = SyncScenarioChannel::new("link-1", "LINK 01", EvaTone::Live);
        channel.target_degrees = 60.0;
        channel.drift_degrees_per_second = 12.0;
        channel.noise_degrees = 0.0;
        SyncScenarioSampler::new(
            vec![channel],
            SyncScenario::Locked,
            0.0,
            30.0,
            90.0,
            1.0,
            12.0,
        )
        .unwrap()
    }

    #[test]
    fn host_clock_eases_from_current_offset_and_preserves_continuity() {
        let mut sampler = sampler();
        assert_eq!(sampler.model().channels[0].offset_degrees, 0.0);
        sampler
            .set_scenario(SyncScenario::Drifting, 0.0, 6.0, false)
            .unwrap();
        assert_eq!(sampler.sample(0.0).channels[0].offset_degrees, 0.0);
        assert!((sampler.sample(3.0).channels[0].offset_degrees - 30.0).abs() < 0.001);
        assert!((sampler.sample(6.0).channels[0].offset_degrees - 60.0).abs() < 0.001);
        let before = sampler.sample(7.0).channels[0].offset_degrees;
        sampler
            .set_scenario(SyncScenario::Locked, 7.0, 2.0, false)
            .unwrap();
        assert!((sampler.model().channels[0].offset_degrees - before).abs() < 0.001);
        assert!((sampler.sample(8.0).channels[0].offset_degrees - 30.0).abs() < 0.001);
    }

    #[test]
    fn lost_slip_integrates_eased_loss_and_reduced_motion_snaps() {
        let mut sampler = sampler();
        sampler
            .set_scenario(SyncScenario::Lost, 0.0, 2.0, false)
            .unwrap();
        // At midpoint, the source ease integral is 0.046875 of the duration.
        let midpoint = sampler.sample(1.0).channels[0].offset_degrees;
        assert!((midpoint - (30.0 + 12.0 * 0.1875)).abs() < 0.001);
        assert!((sampler.model().scope_loss - 0.5).abs() < 0.001);
        let end = sampler.sample(2.0).channels[0].offset_degrees;
        assert!((end - 72.0).abs() < 0.001);
        sampler
            .set_scenario(SyncScenario::Locked, 2.0, 6.0, true)
            .unwrap();
        assert_eq!(sampler.model().channels[0].offset_degrees, 0.0);
    }

    #[test]
    fn history_and_status_follow_source_step_without_an_idle_clock() {
        let mut sampler = sampler();
        let history = &sampler.model().channels[0].history_degrees;
        assert_eq!(history.len(), 240);
        assert!(history.iter().all(|value| *value == 0.0));
        sampler
            .set_scenario(SyncScenario::Drifting, 0.0, 1.0, false)
            .unwrap();
        assert_eq!(sampler.sample(0.049).channels[0].history_degrees[239], 0.0);
        let model = sampler.sample(0.5);
        assert!((model.channels[0].history_degrees[239] - 30.0).abs() < 0.001);
        assert_eq!(model.channels[0].status, Some(SyncState::Drifting));
        assert_eq!(
            sampler.sample(1.0).channels[0].status,
            Some(SyncState::Lost)
        );
        let snapshot = sampler.model().clone();
        assert_eq!(sampler.model(), &snapshot);
    }

    #[test]
    fn four_source_alert_presets_keep_channel_targets_and_timing() {
        let standby = sync_preset(SyncAlertLevel::Standby);
        let contact = sync_preset(SyncAlertLevel::Contact);
        let critical = sync_preset(SyncAlertLevel::Critical);
        let berserk = sync_preset(SyncAlertLevel::Berserk);
        for preset in [&standby, &contact, &critical, &berserk] {
            assert_eq!(preset.channels.len(), 6);
            assert_eq!(preset.threshold_degrees, 30.0);
            assert_eq!(preset.channels[0].id, "l1");
            assert_eq!(preset.channels[5].label, "LINK 06");
        }
        assert_eq!(standby.scenario, SyncScenario::Locked);
        assert_eq!(contact.channels[2].target_degrees, 21.0);
        assert_eq!(critical.channels[2].target_degrees, 47.0);
        assert_eq!(berserk.channels[5].target_degrees, -146.0);
        assert_eq!(berserk.channels[2].drift_degrees_per_second, 31.0);
        assert_eq!(berserk.duration_seconds, 3.0);
        assert_eq!(critical.duration_seconds, 6.0);
    }

    #[test]
    fn host_clock_keeps_frame_resolution_after_a_week() {
        let week = 7.0 * 24.0 * 60.0 * 60.0;
        let mut channel = SyncScenarioChannel::new("a", "A", EvaTone::Live);
        channel.target_degrees = 60.0;
        channel.noise_degrees = 0.0;
        let mut sampler = SyncScenarioSampler::new(
            vec![channel],
            SyncScenario::Locked,
            week,
            30.0,
            90.0,
            1.0,
            12.0,
        )
        .unwrap();
        sampler
            .set_scenario(SyncScenario::Drifting, week, 1.0, false)
            .unwrap();
        let first = sampler.sample(week).channels[0].offset_degrees;
        let next = sampler.sample(week + 1.0 / 60.0).channels[0].offset_degrees;
        assert!(next > first);
        assert!(next < 0.1);
    }

    #[test]
    fn controlled_offsets_override_noise_and_reject_unknown_ids() {
        let mut sampler = sampler();
        sampler
            .set_controlled_offsets(Some(&[("link-1", 181.0)]), 0.0)
            .unwrap();
        assert_eq!(sampler.model().channels[0].offset_degrees, -179.0);
        assert_eq!(sampler.model().scope_loss, 0.0);
        assert_eq!(sampler.sample(1.0).channels[0].offset_degrees, -179.0);
        assert_eq!(
            sampler.set_controlled_offsets(Some(&[("bad", 3.0)]), 1.0),
            Err(SyncError::InvalidChannel)
        );
        assert_eq!(sampler.model().channels[0].offset_degrees, -179.0);
        sampler.set_controlled_offsets(None, 1.0).unwrap();
        assert_eq!(sampler.model().channels[0].offset_degrees, 0.0);
    }
}
