//! Shared playback clock and runtime commands.
use anyhow::{bail, Result};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Pause,
    Resume,
    Toggle,
    Status,
    Stop,
}

impl Command {
    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Toggle => "toggle",
            Self::Status => "status",
            Self::Stop => "stop",
        }
    }

    pub(crate) fn parse(s: &str) -> Result<Self> {
        match s {
            "pause" => Ok(Self::Pause),
            "resume" => Ok(Self::Resume),
            "toggle" => Ok(Self::Toggle),
            "status" => Ok(Self::Status),
            "stop" => Ok(Self::Stop),
            _ => bail!("Unknown control command"),
        }
    }
}

pub struct Clock {
    start: Instant,
    paused_at: Option<Instant>,
    paused_total: Duration,
}

impl Clock {
    pub fn new(now: Instant) -> Self {
        Self {
            start: now,
            paused_at: None,
            paused_total: Duration::ZERO,
        }
    }

    pub fn paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        self.paused_at
            .unwrap_or(now)
            .saturating_duration_since(self.start)
            .saturating_sub(self.paused_total)
    }

    pub fn apply(&mut self, command: Command, now: Instant) {
        let pause = match command {
            Command::Pause => true,
            Command::Resume => false,
            Command::Toggle => !self.paused(),
            Command::Status | Command::Stop => return,
        };
        if pause && !self.paused() {
            self.paused_at = Some(now);
        } else if !pause {
            if let Some(at) = self.paused_at.take() {
                self.paused_total += now.saturating_duration_since(at);
            }
        }
    }

    pub fn status(&self) -> &'static str {
        if self.paused() {
            "paused"
        } else {
            "running"
        }
    }
}


#[cfg(target_os = "linux")]
pub use crate::platform::control::{send, Request, Server};
#[cfg(target_os = "windows")]
pub use crate::platform::control::send;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_pause_freezes_clock_and_resume_is_continuous() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut clock = Clock::new(start);
        clock.apply(Command::Pause, at(3));
        clock.apply(Command::Pause, at(4));
        assert_eq!(clock.status(), "paused");
        assert_eq!(clock.elapsed(at(10)), Duration::from_secs(3));
        clock.apply(Command::Resume, at(10));
        clock.apply(Command::Resume, at(11));
        assert_eq!(clock.status(), "running");
        assert_eq!(clock.elapsed(at(12)), Duration::from_secs(5));
        clock.apply(Command::Toggle, at(12));
        clock.apply(Command::Status, at(14));
        assert_eq!(clock.elapsed(at(15)), Duration::from_secs(5));
        clock.apply(Command::Toggle, at(15));
        assert_eq!(clock.elapsed(at(16)), Duration::from_secs(6));
    }

    #[test]
    fn control_protocol_accepts_only_known_commands() {
        for command in [
            Command::Pause,
            Command::Resume,
            Command::Toggle,
            Command::Status,
            Command::Stop,
        ] {
            assert_eq!(Command::parse(command.wire()).unwrap(), command);
        }
        assert!(Command::parse("quit").is_err());
    }
}
