//! The subset of ATVV v1.0 that the RC003 uses.
//!
//! Facts are from our own captures (`docs/hardware-log.md`) and the MIT
//! ATVVoice project.

use bluer::Uuid;

pub const SERVICE: Uuid = Uuid::from_u128(0xab5e0001_5a21_4f05_bc7d_af01f617b664);
/// Host → remote commands (write with response).
pub const TX: Uuid = Uuid::from_u128(0xab5e0002_5a21_4f05_bc7d_af01f617b664);
/// Remote → host audio frames (notify).
pub const AUDIO: Uuid = Uuid::from_u128(0xab5e0003_5a21_4f05_bc7d_af01f617b664);
/// Remote → host control messages (notify).
pub const CONTROL: Uuid = Uuid::from_u128(0xab5e0004_5a21_4f05_bc7d_af01f617b664);

/// `GET_CAPS`: version 1.0, ADPCM 8 kHz + 16 kHz, on-request + hold-to-talk.
pub const GET_CAPS: [u8; 6] = [0x0a, 0x01, 0x00, 0x00, 0x03, 0x03];

/// `MIC_EXTEND` keeps an open stream alive.
pub fn mic_extend(stream_id: u8) -> [u8; 2] {
    [0x0e, stream_id]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    /// `CAPS_RESP`: the frame size is all we rely on.
    Caps { frame_size: u16 },
    /// `AUDIO_START`: reason 3 is hold-to-talk; codec 2 is ADPCM 16 kHz.
    AudioStart { reason: u8, codec: u8, stream_id: u8 },
    /// `AUDIO_STOP`: reason 2 is the key release, 8 a timeout.
    AudioStop { reason: u8 },
    Other(Vec<u8>),
}

impl Control {
    pub fn parse(data: &[u8]) -> Self {
        match *data {
            [0x0b, _, _, _, _, hi, lo, ..] => Control::Caps { frame_size: u16::from_be_bytes([hi, lo]) },
            [0x04, reason, codec, stream_id, ..] => Control::AudioStart { reason, codec, stream_id },
            [0x00, reason, ..] => Control::AudioStop { reason },
            _ => Control::Other(data.to_vec()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rc003_messages() {
        assert_eq!(
            Control::parse(&[0x0b, 0x01, 0x00, 0x02, 0x03, 0x00, 0x78, 0x00, 0x00]),
            Control::Caps { frame_size: 120 }
        );
        assert_eq!(
            Control::parse(&[0x0b, 0x01, 0x00, 0x00, 0x03, 0x00, 0x78, 0x00, 0x00]),
            Control::Caps { frame_size: 120 }
        );
        assert_eq!(
            Control::parse(&[0x04, 0x03, 0x02, 0x0e]),
            Control::AudioStart { reason: 3, codec: 2, stream_id: 0x0e }
        );
        assert_eq!(Control::parse(&[0x00, 0x02]), Control::AudioStop { reason: 2 });
        assert_eq!(Control::parse(&[0x0c]), Control::Other(vec![0x0c]));
    }
}
