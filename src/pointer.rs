//! The pointer for mouse mode: a virtual pointer from the Wayland
//! wlr-virtual-pointer protocol, which Hyprland offers to any client (no
//! uinput, no root).
//!
//! It runs on its own thread so a held arrow keeps moving the pointer while
//! the worker transcribes or pastes. The connection opens at the first
//! command and opens again after it fails (Hyprland restarted).

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_pointer, wl_registry};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;

use crate::Clock;

/// Linux button codes (`linux/input-event-codes.h`).
pub const BTN_LEFT: u32 = 0x110;
pub const BTN_RIGHT: u32 = 0x111;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Start moving in a direction (each of x, y is -1, 0 or 1) until `Stop`.
    Move(i8, i8),
    Stop,
    Button { code: u32, pressed: bool },
    /// Wheel steps; positive scrolls down.
    Scroll(i32),
    /// Stop moving and release held buttons: leaving mouse mode, or the
    /// remote went away with a key down.
    Reset,
}

/// How often a held arrow moves the pointer.
const TICK: Duration = Duration::from_millis(8);
/// Pointer speed in pixels a second: from `SLOW` when an arrow goes down to
/// `FAST` after `RAMP`, so a tap moves a few pixels and a hold crosses the
/// screen in about two seconds.
const SLOW: f64 = 100.0;
const FAST: f64 = 1600.0;
const RAMP: Duration = Duration::from_millis(1500);
/// Length of one wheel step, as libinput reports a mouse wheel.
const WHEEL_STEP: f64 = 15.0;

pub fn speed(held: Duration) -> f64 {
    let t = (held.as_secs_f64() / RAMP.as_secs_f64()).min(1.0);
    SLOW + (FAST - SLOW) * t * t
}

pub fn spawn(clock: Clock) -> mpsc::Sender<Command> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || run(clock, receiver));
    sender
}

fn run(clock: Clock, receiver: mpsc::Receiver<Command>) {
    let mut device: Option<Device> = None;
    // The direction held and when it went down.
    let mut moving: Option<(i8, i8, Instant)> = None;
    let mut pressed: Vec<u32> = Vec::new();
    // Movement smaller than a pixel, carried to the next tick.
    let mut carry = (0.0f64, 0.0f64);
    loop {
        let command = if moving.is_some() {
            match receiver.recv_timeout(TICK) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match receiver.recv() {
                Ok(command) => Some(command),
                Err(_) => return,
            }
        };
        let result = (|| -> Result<()> {
            let device = match &mut device {
                Some(device) => device,
                None => device.insert(Device::connect()?),
            };
            match command {
                None => {
                    let (x, y, since) = moving.expect("ticks only while moving");
                    let step = speed(since.elapsed()) * TICK.as_secs_f64();
                    carry.0 += step * f64::from(x);
                    carry.1 += step * f64::from(y);
                    let (dx, dy) = (carry.0.trunc(), carry.1.trunc());
                    carry = (carry.0 - dx, carry.1 - dy);
                    if dx != 0.0 || dy != 0.0 {
                        device.motion(dx, dy)?;
                    }
                }
                Some(Command::Move(x, y)) => {
                    moving = Some((x, y, Instant::now()));
                    carry = (0.0, 0.0);
                    // A tap moves at least one pixel.
                    device.motion(f64::from(x), f64::from(y))?;
                }
                Some(Command::Stop) => moving = None,
                Some(Command::Button { code, pressed: down }) => {
                    if down {
                        pressed.push(code);
                    } else {
                        pressed.retain(|&held| held != code);
                    }
                    device.button(code, down)?;
                }
                Some(Command::Scroll(steps)) => device.scroll(steps)?,
                Some(Command::Reset) => {
                    moving = None;
                    for code in std::mem::take(&mut pressed) {
                        device.button(code, false)?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("{:>8} ms  pointer: {error:#}", clock.ms());
            crate::notify("critical", &format!("Mouse mode failed: {error:#}"));
            device = None;
            moving = None;
            pressed.clear();
        }
    }
}

struct Device {
    connection: Connection,
    pointer: ZwlrVirtualPointerV1,
    started: Instant,
    _queue: EventQueue<State>,
}

impl Device {
    fn connect() -> Result<Device> {
        let connection = Connection::connect_to_env().context("connect to the Wayland compositor")?;
        let (globals, mut queue) = registry_queue_init::<State>(&connection).context("list Wayland globals")?;
        let handle = queue.handle();
        let manager: ZwlrVirtualPointerManagerV1 =
            globals.bind(&handle, 1..=1, ()).context("the compositor offers no virtual pointer")?;
        let pointer = manager.create_virtual_pointer(None, &handle, ());
        queue.roundtrip(&mut State).context("create the virtual pointer")?;
        Ok(Device { connection, pointer, started: Instant::now(), _queue: queue })
    }

    fn time(&self) -> u32 {
        self.started.elapsed().as_millis() as u32
    }

    fn motion(&self, dx: f64, dy: f64) -> Result<()> {
        self.pointer.motion(self.time(), dx, dy);
        self.frame()
    }

    fn button(&self, code: u32, pressed: bool) -> Result<()> {
        let state = if pressed { wl_pointer::ButtonState::Pressed } else { wl_pointer::ButtonState::Released };
        self.pointer.button(self.time(), code, state);
        self.frame()
    }

    fn scroll(&self, steps: i32) -> Result<()> {
        self.pointer.axis_source(wl_pointer::AxisSource::Wheel);
        self.pointer.axis_discrete(
            self.time(),
            wl_pointer::Axis::VerticalScroll,
            WHEEL_STEP * f64::from(steps),
            steps,
        );
        self.frame()
    }

    fn frame(&self) -> Result<()> {
        self.pointer.frame();
        self.connection.flush().context("send to the Wayland compositor")
    }
}

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut State,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
    }
}

delegate_noop!(State: ZwlrVirtualPointerManagerV1);
delegate_noop!(State: ZwlrVirtualPointerV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_ramps_up_then_holds() {
        assert_eq!(speed(Duration::ZERO), SLOW);
        assert!(speed(Duration::from_millis(500)) < speed(Duration::from_millis(1000)));
        assert_eq!(speed(RAMP), FAST);
        assert_eq!(speed(Duration::from_secs(10)), FAST);
    }
}
