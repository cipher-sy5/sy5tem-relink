//! IMA/DVI ADPCM decoder (4-bit, high nibble first), as the RC003 sends it.

const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

const INDEX_ADJUST: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// Decoder state. The RC003 never sends `AUDIO_SYNC`, so a new decoder
/// (predictor 0, step index 0) starts every utterance.
#[derive(Debug, Default)]
pub struct Decoder {
    predictor: i32,
    index: usize,
}

impl Decoder {
    fn nibble(&mut self, code: u8) -> i16 {
        let step = STEP_TABLE[self.index];
        let mut diff = step >> 3;
        if code & 1 != 0 {
            diff += step >> 2;
        }
        if code & 2 != 0 {
            diff += step >> 1;
        }
        if code & 4 != 0 {
            diff += step;
        }
        self.predictor = if code & 8 != 0 {
            self.predictor - diff
        } else {
            self.predictor + diff
        }
        .clamp(i16::MIN.into(), i16::MAX.into());
        self.index = (self.index as i32 + INDEX_ADJUST[usize::from(code & 7)]).clamp(0, 88) as usize;
        self.predictor as i16
    }

    /// Decodes one frame, two samples per byte, appending to `out`.
    pub fn decode(&mut self, frame: &[u8], out: &mut Vec<i16>) {
        out.reserve(frame.len() * 2);
        for &byte in frame {
            out.push(self.nibble(byte >> 4));
            out.push(self.nibble(byte & 0x0f));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_codes_from_reset_stay_silent() {
        let mut out = Vec::new();
        Decoder::default().decode(&[0x00, 0x88], &mut out);
        assert_eq!(out, [0, 0, 0, 0]);
    }

    #[test]
    fn follows_the_ima_reference_steps() {
        // From reset: code 7 adds 7>>3 + 7>>2 + 7>>1 + 7 = 0+1+3+7 = 11 and
        // moves the index to 8 (step 16); code 0x0f then subtracts
        // 2+4+8+16 = 30.
        let mut out = Vec::new();
        Decoder::default().decode(&[0x7f], &mut out);
        assert_eq!(out, [11, -19]);
    }

    #[test]
    fn clamps_at_full_scale() {
        let mut decoder = Decoder::default();
        let mut out = Vec::new();
        decoder.decode(&[0x77; 64], &mut out);
        assert_eq!(*out.last().unwrap(), i16::MAX);
    }
}
