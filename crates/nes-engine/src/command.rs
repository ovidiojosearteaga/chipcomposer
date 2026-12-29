//! Bounded transport commands for manual and real-time stepping.

use std::collections::VecDeque;

use nes_domain::InstrumentId;
use nes_hardware::Channel;

/// Maximum register writes carried by one preview command.
pub const MAX_PREVIEW_WRITES: usize = 8;

/// One APU register write carried by a preview command.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreviewRegisterWrite {
    /// APU register address.
    pub address: u16,
    /// Value written to the register.
    pub value: u8,
}

/// Fixed-capacity bounded list of preview register writes.
///
/// The storage is `Copy` and allocation-free so preview commands can travel
/// through the real-time command ring without heap ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewWrites {
    writes: [PreviewRegisterWrite; MAX_PREVIEW_WRITES],
    len: u8,
}

impl PreviewWrites {
    /// Empty write list.
    pub const fn new() -> Self {
        Self::empty()
    }

    /// Empty write list.
    pub const fn empty() -> Self {
        Self {
            writes: [PreviewRegisterWrite {
                address: 0,
                value: 0,
            }; MAX_PREVIEW_WRITES],
            len: 0,
        }
    }

    /// Append one write. Returns `false` when the fixed capacity is full.
    pub fn push(&mut self, write: PreviewRegisterWrite) -> bool {
        let index = self.len as usize;
        if index >= MAX_PREVIEW_WRITES {
            return false;
        }
        self.writes[index] = write;
        self.len += 1;
        true
    }

    /// Number of stored writes.
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether no writes are stored.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Stored writes in execution order.
    pub fn as_slice(&self) -> &[PreviewRegisterWrite] {
        &self.writes[..self.len as usize]
    }
}

impl Default for PreviewWrites {
    fn default() -> Self {
        Self::empty()
    }
}

/// Precompiled note-on/note-off preview command for one channel.
///
/// The compile-time encoder computes the bounded register writes using the
/// canonical compiler's instrument/note encoding so the real-time context only
/// applies writes to its preview APU. Preview is direct-APU audition, not an
/// exported/target-driver capability claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewNoteCommand {
    /// Target APU channel.
    pub channel: Channel,
    /// Instrument whose parameters produced these writes.
    pub instrument: InstrumentId,
    /// Register writes applied at note-on.
    pub note_on: PreviewWrites,
    /// Register writes applied to silence the channel on note-off/stop.
    pub note_off: PreviewWrites,
}

/// Precompiled stop preview command for one channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewStopCommand {
    /// Target APU channel.
    pub channel: Channel,
    /// Register writes applied to silence the channel.
    pub note_off: PreviewWrites,
}

/// Transport command accepted by an [`crate::EngineContext`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransportCommand {
    /// Start or resume playback.
    Play,
    /// Freeze transport and APU state at the next processed frame boundary.
    Pause,
    /// Pause and reset transport to the timeline start.
    Stop,
    /// Seek to an absolute CPU cycle.
    Seek {
        /// Absolute CPU cycle destination.
        cycle: u64,
        /// Seek policy.
        policy: crate::context::SeekPolicy,
    },
    /// Enable/disable timeline looping.
    SetLoop {
        /// Requested loop state.
        enabled: bool,
    },
    /// Start a direct-APU note preview independent of timeline transport.
    PreviewNote(PreviewNoteCommand),
    /// Stop a direct-APU note preview on one channel.
    PreviewStop(PreviewStopCommand),
    /// Immediately fill output with silence and suspend processing.
    PanicSilence,
}

/// Source of fixed-size transport commands.
pub trait CommandSource {
    /// Pop one command, or return `None` when empty.
    fn pop_command(&mut self) -> Option<TransportCommand>;
}

/// Empty command source for offline/manual rendering.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullCommandSource;

impl CommandSource for NullCommandSource {
    fn pop_command(&mut self) -> Option<TransportCommand> {
        None
    }
}

/// Fixed-capacity command queue.
#[derive(Debug, Clone)]
pub struct CommandQueue {
    commands: VecDeque<TransportCommand>,
    capacity: usize,
}

impl CommandQueue {
    /// Create a queue with a fixed capacity.
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            commands: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// Push one command. Returns `false` when full; never grows.
    pub fn push(&mut self, command: TransportCommand) -> bool {
        if self.commands.len() >= self.capacity {
            return false;
        }
        self.commands.push_back(command);
        true
    }

    /// Current queue length.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Fixed capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Remove all pending commands.
    pub fn clear(&mut self) {
        self.commands.clear();
    }
}

impl CommandSource for CommandQueue {
    fn pop_command(&mut self) -> Option<TransportCommand> {
        self.commands.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CommandQueue, CommandSource, MAX_PREVIEW_WRITES, PreviewRegisterWrite, PreviewWrites,
        TransportCommand,
    };

    #[test]
    fn queue_is_bounded_and_preserves_order() {
        let mut queue = CommandQueue::new(2);
        assert!(queue.push(TransportCommand::Play));
        assert!(queue.push(TransportCommand::Pause));
        assert!(!queue.push(TransportCommand::Stop));
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.pop_command(), Some(TransportCommand::Play));
        assert_eq!(queue.pop_command(), Some(TransportCommand::Pause));
        assert_eq!(queue.pop_command(), None);
    }

    #[test]
    fn preview_writes_are_bounded_and_preserve_order() {
        let mut writes = PreviewWrites::empty();
        assert!(writes.is_empty());
        for index in 0..MAX_PREVIEW_WRITES {
            assert!(writes.push(PreviewRegisterWrite {
                address: 0x4000 + index as u16,
                value: index as u8,
            }));
        }
        assert!(!writes.push(PreviewRegisterWrite {
            address: 0x4015,
            value: 0x0F,
        }));
        assert_eq!(writes.len(), MAX_PREVIEW_WRITES);
        assert_eq!(writes.as_slice()[0].address, 0x4000);
        assert_eq!(
            writes.as_slice()[MAX_PREVIEW_WRITES - 1].value,
            (MAX_PREVIEW_WRITES - 1) as u8
        );
    }
}
