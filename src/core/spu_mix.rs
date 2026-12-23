/// Stereo mixing coefficients derived from SOUNDxCNT. Decode them on control
/// writes rather than on every active channel at each 32 kHz SPU tick.
#[derive(Copy, Clone)]
pub(super) struct ChannelMix {
    volume: u8,
    volume_shift: u8,
    left: u8,
    right: u8,
}

impl ChannelMix {
    pub(super) const fn from_fields(volume: u8, divider: u8, pan: u8) -> Self {
        let volume = volume + (volume == 127) as u8;
        let volume_shift = 7 + divider + (divider == 3) as u8;
        let right = pan + (pan == 127) as u8;
        Self {
            volume,
            volume_shift,
            left: 128 - right,
            right,
        }
    }

    #[inline(always)]
    pub(super) fn apply(self, sample: i32) -> (i32, i32) {
        // Preserve the two rounding stages: first volume/divider, then pan.
        // Signed right shifts compose; volume 127 is hardware unity (128/128).
        let sample = (sample * self.volume as i32) >> self.volume_shift;
        ((sample * self.left as i32) >> 7, (sample * self.right as i32) >> 7)
    }
}

impl Default for ChannelMix {
    fn default() -> Self {
        Self::from_fields(0, 0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::ChannelMix;

    fn original(mut sample: i32, volume: u8, mut divider: u8, mut pan: u8) -> (i32, i32) {
        if volume != 127 {
            sample = (sample * volume as i32) >> 7;
        }
        if divider == 3 {
            divider += 1;
        }
        sample >>= divider;
        if pan == 127 {
            pan += 1;
        }
        ((sample * (128 - pan as i32)) >> 7, (sample * pan as i32) >> 7)
    }

    #[test]
    fn all_control_settings_match_original_at_rounding_and_pcm_edges() {
        const SAMPLES: [i32; 21] = [-32768, -32767, -16385, -8193, -1025, -257, -129, -128, -127, -2, -1, 0, 1, 2, 127, 128, 129, 257, 1025, 16385, 32767];
        for volume in 0..=127 {
            for divider in 0..=3 {
                for pan in 0..=127 {
                    let mix = ChannelMix::from_fields(volume, divider, pan);
                    for sample in SAMPLES {
                        assert_eq!(mix.apply(sample), original(sample, volume, divider, pan), "volume={volume} divider={divider} pan={pan} sample={sample}");
                    }
                }
            }
        }
    }

    #[test]
    fn all_pcm_values_match_at_control_boundaries() {
        for volume in [0, 1, 63, 126, 127] {
            for divider in 0..=3 {
                for pan in [0, 1, 63, 64, 126, 127] {
                    let mix = ChannelMix::from_fields(volume, divider, pan);
                    for sample in i16::MIN as i32..=i16::MAX as i32 {
                        assert_eq!(mix.apply(sample), original(sample, volume, divider, pan));
                    }
                }
            }
        }
    }

    #[test]
    fn default_mixer_matches_reset_and_max_volume_retains_signed_full_scale() {
        assert_eq!(ChannelMix::default().apply(-32768), (0, 0));
        assert_eq!(ChannelMix::from_fields(127, 0, 0).apply(-32768), (-32768, 0));
        assert_eq!(ChannelMix::from_fields(127, 0, 127).apply(32767), (0, 32767));
    }
}
