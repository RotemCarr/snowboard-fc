//! C ABI for `fc/arming.h`.

use crate::arming::{Arming, Config, Input, State, FC_ARMING_EVENT_DISARMED};

/// Only ever written by Rust, so C cannot hand us an invalid value.
#[repr(C)]
#[allow(non_camel_case_types)] // these are the C names
pub enum CState {
    FC_ARMING_DISARMED,
    FC_ARMING_ARMED,
    FC_ARMING_FAILSAFE,
}

/// Internal state. The caller owns the storage; the fields are private.
#[repr(C)]
pub struct Ctx {
    // A plain integer: an out-of-range enum value read from C memory would be
    // undefined behaviour, while this can be checked.
    state: u8,
    prev_arm_switch: bool,
    needs_switch_off: bool,
    failsafe_reasons: u32,
}

const CTX_DISARMED: u8 = 0;
const CTX_ARMED: u8 = 1;
const CTX_FAILSAFE: u8 = 2;

/// Outputs of one step.
#[repr(C)]
pub struct Output {
    motors_enabled: bool,
    state: CState,
    /// FC_ARMING_BLOCK_*
    block_reasons: u32,
    /// FC_ARMING_FAILSAFE_*, latched
    failsafe_reasons: u32,
    /// FC_ARMING_EVENT_*, one-shot
    events: u32,
}

impl From<State> for CState {
    fn from(state: State) -> Self {
        match state {
            State::Disarmed => CState::FC_ARMING_DISARMED,
            State::Armed => CState::FC_ARMING_ARMED,
            State::Failsafe { .. } => CState::FC_ARMING_FAILSAFE,
        }
    }
}

impl From<&Arming> for Ctx {
    fn from(a: &Arming) -> Self {
        let (state, failsafe_reasons) = match a.state {
            State::Disarmed => (CTX_DISARMED, 0),
            State::Armed => (CTX_ARMED, 0),
            State::Failsafe { reasons } => (CTX_FAILSAFE, reasons),
        };
        Ctx {
            state,
            prev_arm_switch: a.prev_arm_switch,
            needs_switch_off: a.needs_switch_off,
            failsafe_reasons,
        }
    }
}

/// Fills `cfg` with default thresholds.
#[no_mangle]
pub unsafe extern "C" fn fc_arming_config_default(cfg: *mut Config) {
    unsafe { cfg.write(Config::default()) }
}

/// DISARMED, with the arm switch assumed on: it must be cycled before arming.
#[no_mangle]
pub unsafe extern "C" fn fc_arming_init(ctx: *mut Ctx) {
    unsafe { ctx.write(Ctx::from(&Arming::default())) }
}

/// Advances the state machine by one tick and fills `out`.
#[no_mangle]
pub unsafe extern "C" fn fc_arming_step(
    cfg: *const Config,
    ctx: *mut Ctx,
    input: *const Input,
    out: *mut Output,
) {
    let (cfg, ctx, input) = unsafe { (&*cfg, &mut *ctx, &*input) };

    let (state, corrupt) = match ctx.state {
        CTX_DISARMED => (State::Disarmed, false),
        CTX_ARMED => (State::Armed, false),
        CTX_FAILSAFE => (State::Failsafe { reasons: ctx.failsafe_reasons }, false),
        _ => (State::Disarmed, true),
    };
    let mut arming = Arming {
        state,
        // After a corrupt state, hide any switch edge so this step cannot arm.
        prev_arm_switch: ctx.prev_arm_switch || corrupt,
        needs_switch_off: ctx.needs_switch_off,
    };

    let mut report = arming.step(cfg, input);
    if corrupt {
        report.events |= FC_ARMING_EVENT_DISARMED;
    }

    *ctx = Ctx::from(&arming);
    let output = Output {
        motors_enabled: arming.state == State::Armed,
        state: arming.state.into(),
        block_reasons: report.block_reasons,
        failsafe_reasons: ctx.failsafe_reasons,
        events: report.events,
    };
    unsafe { out.write(output) }
}
