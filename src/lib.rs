use nice_plug::prelude::*;
use nice_plug_egui::EguiEditorState;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub mod chroma;
mod editor;
pub mod key;

use chroma::{ChromaAnalyzer, BINS};
use key::Profile;

/// The Window knob's top, which means "keep everything since the last reset".
pub const WHOLE_TRACK_SECONDS: f32 = 300.0;

/// What the analysis has heard so far, copied out of the audio thread for the editor.
pub struct ChromaFrame {
    /// Everything heard since the last reset, faded by the window.
    pub profile: [f32; BINS],
    /// The latest analysis alone.
    pub frame: [f32; BINS],
    /// Seconds of music heard since the last reset.
    pub heard: f32,
    /// Counts up with each new analysis, so the editor knows when one arrives.
    pub generation: u64,
}

impl Default for ChromaFrame {
    fn default() -> Self {
        Self {
            profile: [0.0; BINS],
            frame: [0.0; BINS],
            heard: 0.0,
            generation: 0,
        }
    }
}

/// What the audio thread and the editor share.
pub struct Shared {
    /// The audio thread only ever `try_lock`s this and skips an update if the editor holds it.
    pub chroma: Mutex<ChromaFrame>,
    /// Set by the editor to start listening afresh. The audio thread clears it.
    pub reset: AtomicBool,
    /// While set, the analysis ignores its input and keeps the result it has.
    pub hold: AtomicBool,
    pub generation: AtomicU64,
}

pub struct KeyDetector {
    params: Arc<DetectorParams>,
    shared: Arc<Shared>,
    editor_state: Arc<EguiEditorState>,
    /// Created in `activate()`, once the sample rate is known.
    analyzer: Option<ChromaAnalyzer>,
}

#[derive(Params)]
pub struct DetectorParams {
    /// How many seconds of music the key is judged on. The top of the range keeps everything
    /// since the last reset.
    #[id = "window"]
    pub window: FloatParam,

    /// The key profiles the music is compared with.
    #[id = "profile"]
    pub profile: EnumParam<Profile>,
}

impl DetectorParams {
    /// The window in seconds, or infinity for the whole track.
    pub fn window_seconds(&self) -> f32 {
        let window = self.window.value();
        if window >= WHOLE_TRACK_SECONDS {
            f32::INFINITY
        } else {
            window
        }
    }
}

fn format_window(seconds: f32) -> String {
    if seconds >= WHOLE_TRACK_SECONDS {
        "Whole track".to_owned()
    } else if seconds >= 60.0 {
        format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60)
    } else {
        format!("{seconds:.0} s")
    }
}

impl DetectorParams {
    fn new() -> Self {
        Self {
            window: FloatParam::new(
                "Window",
                WHOLE_TRACK_SECONDS,
                FloatRange::Skewed {
                    min: 5.0,
                    max: WHOLE_TRACK_SECONDS,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_step_size(1.0)
            .with_value_to_string(Arc::new(format_window)),
            profile: EnumParam::new("Profile", Profile::Shaath),
        }
    }
}

impl Default for KeyDetector {
    fn default() -> Self {
        Self {
            params: Arc::new(DetectorParams::new()),
            shared: Arc::new(Shared {
                chroma: Mutex::new(ChromaFrame::default()),
                reset: AtomicBool::new(false),
                hold: AtomicBool::new(false),
                generation: AtomicU64::new(0),
            }),
            editor_state: editor::default_state(),
            analyzer: None,
        }
    }
}

impl KeyDetector {
    fn publish(&self) {
        let Some(analyzer) = self.analyzer.as_ref() else {
            return;
        };
        // Never wait for the editor here: it's fine to skip an update.
        if let Ok(mut chroma) = self.shared.chroma.try_lock() {
            chroma.profile = *analyzer.profile();
            chroma.frame = *analyzer.frame();
            chroma.heard = analyzer.heard();
            chroma.generation = self.shared.generation.fetch_add(1, Ordering::Relaxed) + 1;
        }
    }
}

impl Plugin for KeyDetector {
    const NAME: &'static str = "Open Key Detector";
    const VENDOR: &'static str = "hamelatoire";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    type Editor = editor::Editor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.editor_state.clone(), self.params.clone(), self.shared.clone())
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        // A new sample rate means new FFT bins, so the analysis starts over.
        self.analyzer = Some(ChromaAnalyzer::new(buffer_config.sample_rate));
        *self.shared.chroma.lock().unwrap_or_else(|e| e.into_inner()) = ChromaFrame::default();
        true
    }

    fn reset(&mut self) {
        // Hosts call this when playback restarts, which is no reason to forget the key: only
        // the Reset button does that. Old samples in the FFT's buffer don't matter either.
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // Unlike the meters in the family, this keeps listening with the editor closed, so the
        // key is ready when the editor opens (ADR 0004).
        let Some(analyzer) = self.analyzer.as_mut() else {
            return ProcessStatus::Normal;
        };
        if self.shared.reset.swap(false, Ordering::Relaxed) {
            analyzer.reset();
            self.publish();
            return ProcessStatus::Normal;
        }
        if self.shared.hold.load(Ordering::Relaxed) {
            return ProcessStatus::Normal;
        }
        let window = self.params.window_seconds();
        let channels = buffer.channels().max(1) as f32;
        for samples in buffer.iter_samples() {
            let sum: f32 = samples.into_iter().map(|s| *s).sum();
            let measured = self
                .analyzer
                .as_mut()
                .is_some_and(|analyzer| analyzer.push(sum / channels, window));
            if measured {
                self.publish();
            }
        }
        ProcessStatus::Normal
    }
}

impl ClapPlugin for KeyDetector {
    const CLAP_ID: &'static str = "com.hamelatoire.key-detector";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Detects the key and scale of the music");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Analyzer,
        ClapFeature::Mono,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for KeyDetector {
    const VST3_CLASS_ID: [u8; 16] = *b"HamelatoireKeyDt";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Analyzer];
}

nice_export_clap!(KeyDetector);
nice_export_vst3!(KeyDetector);
