//! Audio-output adapter tests that do not require a physical playback device.

use nes_audio_output::{
    AudioOutputConfig, AudioOutputError, AudioSampleFormat, AudioStreamHandle,
    DeviceFormatConverter, OutputSample,
};
use nes_engine::{Timeline, TimelineContextFactory};
use nes_hardware::Region;

#[test]
fn default_config_uses_system_defaults() {
    let config = AudioOutputConfig::default();
    assert!(config.device.is_none());
    assert!(config.requested_sample_rate.is_none());
    assert!(config.requested_buffer_frames.is_none());
}

#[test]
fn unknown_device_name_fails_closed() {
    let timeline = Timeline::builder(Region::Ntsc).build().unwrap();
    let config = AudioOutputConfig {
        device: Some("chipcomposer-no-such-device".to_owned()),
        ..AudioOutputConfig::default()
    };
    match AudioStreamHandle::start(&config, Box::new(timeline), TimelineContextFactory) {
        Err(AudioOutputError::NoDevice) => {}
        Ok(_) => panic!("unexpectedly opened an output device"),
        Err(other) => panic!("expected no-device error, got {other:?}"),
    }
}

#[test]
fn canonical_conversion_targets_are_stable() {
    assert_eq!(i16::from_canonical(-1), -1);
    assert_eq!(u16::from_canonical(i16::MIN), 0);
    assert_eq!(u16::from_canonical(i16::MAX), 65_535);
    assert!((f32::from_canonical(i16::MIN) + 1.0).abs() < f32::EPSILON);
}

#[test]
fn converter_handles_more_frames_than_one_scratch_block() {
    struct Ramp(i16);
    impl nes_engine::EngineContext for Ramp {
        fn process_mono_frames(
            &mut self,
            output_frames: &mut [i16],
            _commands: &mut dyn nes_engine::CommandSource,
        ) {
            for sample in output_frames {
                *sample = self.0;
                self.0 = self.0.saturating_add(1);
            }
        }
    }

    let mut converter = DeviceFormatConverter::new(2, 2);
    let mut engine = Ramp(0);
    let mut output = vec![0u16; 12];
    converter.render_into(&mut engine, &mut output);
    assert_eq!(output[0], 32_768);
    assert_eq!(output[1], 32_768);
    assert_eq!(output[4], 32_770);
    assert_eq!(output[11], 32_773);
}

#[test]
fn sample_format_names_are_stable() {
    assert_eq!(AudioSampleFormat::I16.as_str(), "i16");
    assert_eq!(AudioSampleFormat::U16.as_str(), "u16");
    assert_eq!(AudioSampleFormat::F32.as_str(), "f32");
}

#[test]
fn steady_state_device_conversion_allocates_nothing() {
    struct Ramp(i16);
    impl nes_engine::EngineContext for Ramp {
        fn process_mono_frames(
            &mut self,
            output_frames: &mut [i16],
            _commands: &mut dyn nes_engine::CommandSource,
        ) {
            for sample in output_frames {
                *sample = self.0;
                self.0 = self.0.saturating_add(1);
            }
        }
    }

    let mut converter = DeviceFormatConverter::new(64, 2);
    let mut engine = Ramp(0);
    let mut output = vec![0f32; 128];
    // Warm allocation-counter TLS outside the measured closure.
    let _ = allocation_counter::measure(|| {});
    let info = allocation_counter::measure(|| {
        converter.render_into(&mut engine, &mut output);
    });
    assert_zero_alloc_and_dealloc("f32 converter", info);
}

/// Assert zero allocations AND zero deallocations (a deallocation of a
/// pre-existing allocation has `count_total == 0`, `count_current < 0`).
fn assert_zero_alloc_and_dealloc(context: &str, info: allocation_counter::AllocationInfo) {
    let deallocations = i128::from(info.count_total) - i128::from(info.count_current);
    let dealloc_bytes = i128::from(info.bytes_total) - i128::from(info.bytes_current);
    assert_eq!(info.count_total, 0, "{context}: allocated {info:?}");
    assert_eq!(deallocations, 0, "{context}: deallocated {info:?}");
    assert_eq!(info.count_current, 0, "{context}: count_current {info:?}");
    assert_eq!(info.bytes_total, 0, "{context}: bytes_total {info:?}");
    assert_eq!(info.bytes_current, 0, "{context}: bytes_current {info:?}");
    assert_eq!(dealloc_bytes, 0, "{context}: deallocated bytes {info:?}");
}

fn assert_conversion_zero_alloc_and_dealloc<T>(format_name: &str)
where
    T: OutputSample + Copy + Default,
{
    struct Ramp(i16);
    impl nes_engine::EngineContext for Ramp {
        fn process_mono_frames(
            &mut self,
            output_frames: &mut [i16],
            _commands: &mut dyn nes_engine::CommandSource,
        ) {
            for sample in output_frames {
                *sample = self.0;
                self.0 = self.0.saturating_add(1);
            }
        }
    }

    let blocks = [1usize, 7, 31, 64, 65, 255, 1024, 4096, 9000];
    for channels in [1u16, 2, 3] {
        let mut converter = DeviceFormatConverter::new(64, channels);
        let mut engine = Ramp(0);
        let max_samples = 9000 * usize::from(channels);
        let mut output = vec![T::default(); max_samples];
        // Warm upfront; closure does only conversion work.
        let _ = allocation_counter::measure(|| {});
        let info = allocation_counter::measure(|| {
            for _ in 0..3usize {
                for frames in blocks {
                    let samples = frames * usize::from(channels);
                    converter.render_into(&mut engine, &mut output[..samples]);
                }
            }
        });
        assert_zero_alloc_and_dealloc(
            &format!("{format_name}/channels={channels} conversion"),
            info,
        );
    }
}

#[test]
fn format_conversion_all_targets_channels_sizes_zero_alloc_and_dealloc() {
    assert_conversion_zero_alloc_and_dealloc::<i16>("i16");
    assert_conversion_zero_alloc_and_dealloc::<u16>("u16");
    assert_conversion_zero_alloc_and_dealloc::<f32>("f32");
}

#[test]
fn cpal_controller_fails_closed_for_unknown_device() {
    use nes_audio_output::CpalPlaybackController;
    let timeline = Timeline::builder(Region::Ntsc).build().unwrap();
    let config = AudioOutputConfig {
        device: Some("chipcomposer-no-such-controller-device".to_owned()),
        ..AudioOutputConfig::default()
    };
    match CpalPlaybackController::start(&config, Box::new(timeline), TimelineContextFactory) {
        Err(AudioOutputError::NoDevice) => {}
        Ok(_) => panic!("unexpectedly opened a controller device"),
        Err(other) => panic!("expected no-device error, got {other:?}"),
    }
}
