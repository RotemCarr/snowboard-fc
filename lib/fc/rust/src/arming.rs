//! Arming state machine. The rules are documented in `lib/fc/include/fc/arming.h`.
#![forbid(unsafe_code)]

// Reasons arming is currently refused. Recomputed every step.
pub const FC_ARMING_BLOCK_THROTTLE_HIGH: u32 = 1 << 0;
pub const FC_ARMING_BLOCK_NO_RC_LINK: u32 = 1 << 1;
pub const FC_ARMING_BLOCK_IMU_UNHEALTHY: u32 = 1 << 2;
pub const FC_ARMING_BLOCK_GYRO_NOT_CAL: u32 = 1 << 3;
pub const FC_ARMING_BLOCK_BATTERY_LOW: u32 = 1 << 4;
pub const FC_ARMING_BLOCK_SWITCH_NOT_CYCLED: u32 = 1 << 5;

// Reasons for entering FAILSAFE. Latched until the next disarm.
pub const FC_ARMING_FAILSAFE_RC_LOST: u32 = 1 << 0;
pub const FC_ARMING_FAILSAFE_IMU_FAULT: u32 = 1 << 1;
pub const FC_ARMING_FAILSAFE_BATTERY_CRITICAL: u32 = 1 << 2;

// One-shot flags, valid only for the step that produced them.
pub const FC_ARMING_EVENT_ARMED: u32 = 1 << 0;
pub const FC_ARMING_EVENT_DISARMED: u32 = 1 << 1;
pub const FC_ARMING_EVENT_FAILSAFE: u32 = 1 << 2;

/// The latched reasons live inside `Failsafe`, so no other state can carry them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Disarmed,
    Armed,
    Failsafe { reasons: u32 },
}

/// Inputs: one snapshot per step.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Monotonic time, microseconds.
    pub now_us: u64,
    /// Time of the last valid RC frame, same clock. 0 means never.
    pub rc_last_frame_us: u64,
    pub arm_switch: bool,
    /// 0.0 to 1.0. NaN or out of range counts as high.
    pub throttle: f32,
    pub imu_healthy: bool,
    pub gyro_calibrated: bool,
    pub battery_voltage_v: f32,
}

/// Thresholds.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub throttle_low_max: f32,
    pub rc_timeout_us: u32,
    pub battery_min_arm_v: f32,
    pub battery_critical_v: f32,
}

impl Default for Config {
    /// Same defaults as lib/fc/src/arming.c: a 4S LiPo, thresholds per cell.
    fn default() -> Self {
        const CELLS: f32 = 4.0;
        Self {
            throttle_low_max: 0.05,
            rc_timeout_us: 300_000,
            battery_min_arm_v: 3.5 * CELLS,
            battery_critical_v: 3.1 * CELLS,
        }
    }
}

/// What one step reports besides the new state.
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub block_reasons: u32,
    pub events: u32,
}

#[derive(Debug)]
pub struct Arming {
    pub state: State,
    pub prev_arm_switch: bool,
    pub needs_switch_off: bool,
}

impl Default for Arming {
    /// The switch is assumed on, so it must be cycled before the first arming.
    fn default() -> Self {
        Self { state: State::Disarmed, prev_arm_switch: true, needs_switch_off: true }
    }
}

impl Arming {
    pub fn step(&mut self, cfg: &Config, input: &Input) -> Report {
        if !input.arm_switch {
            self.needs_switch_off = false;
        }
        let block_reasons = self.block_reasons(cfg, input);
        let rising_edge = input.arm_switch && !self.prev_arm_switch;
        self.prev_arm_switch = input.arm_switch;

        let (next, events) = match self.state {
            State::Disarmed if rising_edge && block_reasons == 0 => (State::Armed, FC_ARMING_EVENT_ARMED),
            // Checked before failsafe: switching off always wins.
            State::Armed if !input.arm_switch => (State::Disarmed, FC_ARMING_EVENT_DISARMED),
            State::Armed => match failsafe_reasons(cfg, input) {
                0 => (State::Armed, 0),
                reasons => (State::Failsafe { reasons }, FC_ARMING_EVENT_FAILSAFE),
            },
            State::Failsafe { .. } if !input.arm_switch && rc_link_valid(cfg, input) => {
                (State::Disarmed, FC_ARMING_EVENT_DISARMED)
            }
            unchanged @ (State::Disarmed | State::Failsafe { .. }) => (unchanged, 0),
        };
        self.state = next;

        Report { block_reasons, events }
    }

    fn block_reasons(&self, cfg: &Config, input: &Input) -> u32 {
        // The comparisons are written so that NaN always blocks.
        let throttle_low = (0.0..=cfg.throttle_low_max).contains(&input.throttle);
        let battery_ok = input.battery_voltage_v >= cfg.battery_min_arm_v;

        flag(!throttle_low, FC_ARMING_BLOCK_THROTTLE_HIGH)
            | flag(!rc_link_valid(cfg, input), FC_ARMING_BLOCK_NO_RC_LINK)
            | flag(!input.imu_healthy, FC_ARMING_BLOCK_IMU_UNHEALTHY)
            | flag(!input.gyro_calibrated, FC_ARMING_BLOCK_GYRO_NOT_CAL)
            | flag(!battery_ok, FC_ARMING_BLOCK_BATTERY_LOW)
            | flag(self.needs_switch_off, FC_ARMING_BLOCK_SWITCH_NOT_CYCLED)
    }
}

fn failsafe_reasons(cfg: &Config, input: &Input) -> u32 {
    let battery_critical = input.battery_voltage_v < cfg.battery_critical_v;

    flag(!rc_link_valid(cfg, input), FC_ARMING_FAILSAFE_RC_LOST)
        | flag(!input.imu_healthy, FC_ARMING_FAILSAFE_IMU_FAULT)
        | flag(battery_critical, FC_ARMING_FAILSAFE_BATTERY_CRITICAL)
}

/// 0 means no frame was ever received. A frame from the future is invalid.
fn rc_link_valid(cfg: &Config, input: &Input) -> bool {
    input.rc_last_frame_us != 0
        && input
            .now_us
            .checked_sub(input.rc_last_frame_us)
            .is_some_and(|age| age < u64::from(cfg.rc_timeout_us))
}

fn flag(condition: bool, bit: u32) -> u32 {
    if condition { bit } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEALTHY: Input = Input {
        now_us: 1_000_000,
        rc_last_frame_us: 1_000_000,
        arm_switch: false,
        throttle: 0.0,
        imu_healthy: true,
        gyro_calibrated: true,
        battery_voltage_v: 16.0,
    };
    const ON: Input = Input { arm_switch: true, ..HEALTHY };

    fn armed() -> Arming {
        let mut a = Arming::default();
        a.step(&Config::default(), &HEALTHY);
        assert_eq!(a.step(&Config::default(), &ON).events, FC_ARMING_EVENT_ARMED);
        a
    }

    #[test]
    fn switch_held_on_at_boot_does_not_arm() {
        let mut a = Arming::default();
        let report = a.step(&Config::default(), &ON);
        assert_eq!(report.block_reasons, FC_ARMING_BLOCK_SWITCH_NOT_CYCLED);
        assert_eq!(a.state, State::Disarmed);
    }

    #[test]
    fn lost_link_latches_failsafe_until_switch_off() {
        let mut a = armed();
        a.step(&Config::default(), &Input { rc_last_frame_us: 0, ..ON });
        let latched = State::Failsafe { reasons: FC_ARMING_FAILSAFE_RC_LOST };
        assert_eq!(a.state, latched);
        a.step(&Config::default(), &ON); // link is back, switch still on
        assert_eq!(a.state, latched);
        a.step(&Config::default(), &HEALTHY);
        assert_eq!(a.state, State::Disarmed);
    }

    #[test]
    fn disarm_wins_over_failsafe() {
        let mut a = armed();
        let report = a.step(&Config::default(), &Input { imu_healthy: false, ..HEALTHY });
        assert_eq!((a.state, report.events), (State::Disarmed, FC_ARMING_EVENT_DISARMED));
    }

    #[test]
    fn nan_blocks_arming() {
        let mut a = Arming::default();
        let input = Input { throttle: f32::NAN, battery_voltage_v: f32::NAN, ..HEALTHY };
        let want = FC_ARMING_BLOCK_THROTTLE_HIGH | FC_ARMING_BLOCK_BATTERY_LOW;
        assert_eq!(a.step(&Config::default(), &input).block_reasons, want);
    }
}
