use cosmic::iced::Color;
use cosmic::widget::image::Handle;
use std::f32::consts::PI;

/// Visual layout style for procedural stage backgrounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundStyle {
    #[default]
    LinearGradient,
    RadialGlow,
    AuroraMesh,
    StarfieldBokeh,
}

impl BackgroundStyle {
    pub const ALL: [BackgroundStyle; 4] = [
        BackgroundStyle::LinearGradient,
        BackgroundStyle::RadialGlow,
        BackgroundStyle::AuroraMesh,
        BackgroundStyle::StarfieldBokeh,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BackgroundStyle::LinearGradient => "Linear Gradient",
            BackgroundStyle::RadialGlow => "Radial Spotlight",
            BackgroundStyle::AuroraMesh => "Aurora Mesh",
            BackgroundStyle::StarfieldBokeh => "Floating Bokeh",
        }
    }
}

/// Motion behavior applied to the procedural background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundAnimation {
    #[default]
    Static,
    BreathingGlow,
    FlowingWave,
    AuroraDrift,
}

impl BackgroundAnimation {
    pub const ALL: [BackgroundAnimation; 4] = [
        BackgroundAnimation::Static,
        BackgroundAnimation::BreathingGlow,
        BackgroundAnimation::FlowingWave,
        BackgroundAnimation::AuroraDrift,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BackgroundAnimation::Static => "Static (No Motion)",
            BackgroundAnimation::BreathingGlow => "Breathing Pulse",
            BackgroundAnimation::FlowingWave => "Flowing Wave",
            BackgroundAnimation::AuroraDrift => "Aurora Drift",
        }
    }
}

/// Full specification for a custom professional stage background.
#[derive(Debug, Clone, PartialEq)]
pub struct ProceduralBackground {
    pub style: BackgroundStyle,
    pub animation: BackgroundAnimation,
    pub color_primary: (u8, u8, u8),
    pub color_secondary: (u8, u8, u8),
    pub color_accent: (u8, u8, u8),
    pub angle_degrees: f32,
    pub speed: f32,
    pub vignette: f32,
}

impl Default for ProceduralBackground {
    fn default() -> Self {
        Self {
            style: BackgroundStyle::AuroraMesh,
            animation: BackgroundAnimation::AuroraDrift,
            color_primary: (12, 22, 56),    // Deep sanctuary navy
            color_secondary: (78, 28, 128), // Royal purple
            color_accent: (20, 155, 175),   // Cyan-teal highlight
            angle_degrees: 135.0,
            speed: 0.7,
            vignette: 0.35,
        }
    }
}

impl ProceduralBackground {
    pub fn is_animated(&self) -> bool {
        self.animation != BackgroundAnimation::Static
    }

    pub fn primary_color(&self) -> Color {
        let (r, g, b) = self.color_primary;
        Color::from_rgb8(r, g, b)
    }

    pub fn secondary_color(&self) -> Color {
        let (r, g, b) = self.color_secondary;
        Color::from_rgb8(r, g, b)
    }

    pub fn accent_color(&self) -> Color {
        let (r, g, b) = self.color_accent;
        Color::from_rgb8(r, g, b)
    }

    /// Renders a smooth 480x270 RGBA frame (upscales cleanly via GPU bilinear filtering).
    pub fn render_frame(&self, time_secs: f32) -> Handle {
        const W: u32 = 240;
        const H: u32 = 135;

        let mut rgba = vec![0u8; (W * H * 4) as usize];
        let t = if self.is_animated() {
            time_secs * self.speed
        } else {
            0.0
        };

        let rad = self.angle_degrees.to_radians();
        let dir_x = rad.cos();
        let dir_y = rad.sin();

        let c1 = (
            self.color_primary.0 as f32,
            self.color_primary.1 as f32,
            self.color_primary.2 as f32,
        );
        let c2 = (
            self.color_secondary.0 as f32,
            self.color_secondary.1 as f32,
            self.color_secondary.2 as f32,
        );
        let c3 = (
            self.color_accent.0 as f32,
            self.color_accent.1 as f32,
            self.color_accent.2 as f32,
        );

        // Precompute bokeh orb positions for StarfieldBokeh style
        let orbs: [(f32, f32, f32, f32); 7] = [
            (
                0.20 + 0.08 * (t * 0.7).sin(),
                0.30 + 0.10 * (t * 0.5).cos(),
                0.26,
                0.55,
            ),
            (
                0.78 + 0.09 * (t * 0.6 + 1.2).cos(),
                0.25 + 0.08 * (t * 0.8).sin(),
                0.30,
                0.50,
            ),
            (
                0.50 + 0.12 * (t * 0.4 + 2.1).sin(),
                0.65 + 0.09 * (t * 0.5 + 0.7).cos(),
                0.34,
                0.60,
            ),
            (
                0.15 + 0.06 * (t * 0.9 + 3.0).cos(),
                0.78 + 0.07 * (t * 0.6).sin(),
                0.22,
                0.45,
            ),
            (
                0.85 + 0.07 * (t * 0.5 + 4.1).sin(),
                0.72 + 0.08 * (t * 0.7 + 1.5).cos(),
                0.25,
                0.50,
            ),
            (
                0.38 + 0.10 * (t * 0.65 + 0.4).cos(),
                0.22 + 0.09 * (t * 0.45 + 2.4).sin(),
                0.20,
                0.40,
            ),
            (
                0.64 + 0.08 * (t * 0.55 + 5.0).sin(),
                0.45 + 0.11 * (t * 0.6 + 1.1).cos(),
                0.28,
                0.52,
            ),
        ];

        for y in 0..H {
            let ny = y as f32 / (H - 1) as f32;
            let dy_center = ny - 0.5;

            for x in 0..W {
                let nx = x as f32 / (W - 1) as f32;
                let dx_center = nx - 0.5;

                // Apply motion distortion depending on animation mode
                let (ux, uy, pulse) = match self.animation {
                    BackgroundAnimation::Static => (nx, ny, 0.0),
                    BackgroundAnimation::BreathingGlow => {
                        let p = (t * 1.4).sin() * 0.18;
                        (nx, ny, p)
                    }
                    BackgroundAnimation::FlowingWave => {
                        let wave_x = nx + 0.08 * (ny * PI * 2.0 + t * 1.5).sin();
                        let wave_y = ny + 0.06 * (nx * PI * 2.0 + t * 1.2).cos();
                        (
                            wave_x.clamp(0.0, 1.0),
                            wave_y.clamp(0.0, 1.0),
                            0.05 * (t * 1.2).sin(),
                        )
                    }
                    BackgroundAnimation::AuroraDrift => {
                        let drift_x = nx + 0.12 * (ny * 3.2 + t * 0.9).sin();
                        let drift_y = ny + 0.10 * (nx * 2.8 - t * 0.75).cos();
                        (
                            drift_x.clamp(0.0, 1.0),
                            drift_y.clamp(0.0, 1.0),
                            0.10 * (t * 0.8 + nx * 2.0).sin(),
                        )
                    }
                };

                let mut rgb = match self.style {
                    BackgroundStyle::LinearGradient => {
                        let proj =
                            ((ux - 0.5) * dir_x + (uy - 0.5) * dir_y + 0.5 + pulse).clamp(0.0, 1.0);
                        sample_3_stop(c1, c2, c3, proj)
                    }
                    BackgroundStyle::RadialGlow => {
                        let dist = (((ux - 0.5) * 1.35).powi(2) + (uy - 0.5).powi(2)).sqrt();
                        let radial = (dist * 1.35 - pulse).clamp(0.0, 1.0);
                        // Brighter accent/secondary in center, primary at edges
                        sample_3_stop(c3, c2, c1, radial)
                    }
                    BackgroundStyle::AuroraMesh => {
                        let band1 =
                            (0.5 + 0.5 * ((ux * 2.4 + uy * 1.6 + t * 0.7).sin())).clamp(0.0, 1.0);
                        let band2 =
                            (0.5 + 0.5 * ((ux * 1.8 - uy * 2.7 - t * 0.55).cos())).clamp(0.0, 1.0);
                        let base = lerp_rgb(c1, c2, band1);
                        lerp_rgb(base, c3, band2 * 0.65)
                    }
                    BackgroundStyle::StarfieldBokeh => {
                        let proj = ((ux - 0.5) * dir_x + (uy - 0.5) * dir_y + 0.5).clamp(0.0, 1.0);
                        let mut base = lerp_rgb(c1, c2, proj);
                        for (ox, oy, radius, intensity) in orbs {
                            let d = (((nx - ox) * 1.77).powi(2) + (ny - oy).powi(2)).sqrt();
                            if d < radius {
                                let falloff = (1.0 - d / radius).powi(2) * intensity;
                                base = lerp_rgb(base, c3, falloff.clamp(0.0, 0.85));
                            }
                        }
                        base
                    }
                };

                // Edge vignette for crisp lyric legibility
                if self.vignette > 0.001 {
                    let edge_dist = (dx_center * dx_center * 1.6 + dy_center * dy_center * 1.6)
                        .sqrt()
                        .clamp(0.0, 1.0);
                    let dim = 1.0 - (edge_dist * edge_dist * self.vignette).clamp(0.0, 0.85);
                    rgb.0 *= dim;
                    rgb.1 *= dim;
                    rgb.2 *= dim;
                }

                let idx = ((y * W + x) * 4) as usize;
                rgba[idx] = rgb.0.clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = rgb.1.clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = rgb.2.clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = 255;
            }
        }

        Handle::from_rgba(W, H, rgba)
    }
}

#[inline]
fn lerp_rgb(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

#[inline]
fn sample_3_stop(
    c1: (f32, f32, f32),
    c2: (f32, f32, f32),
    c3: (f32, f32, f32),
    t: f32,
) -> (f32, f32, f32) {
    if t < 0.5 {
        lerp_rgb(c1, c2, t * 2.0)
    } else {
        lerp_rgb(c2, c3, (t - 0.5) * 2.0)
    }
}

/// Curated church & stage color schemes.
pub struct BackgroundPreset {
    pub name: &'static str,
    pub config: ProceduralBackground,
}

pub fn built_in_presets() -> Vec<BackgroundPreset> {
    vec![
        BackgroundPreset {
            name: "Sanctuary Aurora",
            config: ProceduralBackground {
                style: BackgroundStyle::AuroraMesh,
                animation: BackgroundAnimation::AuroraDrift,
                color_primary: (12, 22, 56),
                color_secondary: (78, 28, 128),
                color_accent: (20, 155, 175),
                angle_degrees: 135.0,
                speed: 0.7,
                vignette: 0.35,
            },
        },
        BackgroundPreset {
            name: "Royal Revival",
            config: ProceduralBackground {
                style: BackgroundStyle::RadialGlow,
                animation: BackgroundAnimation::BreathingGlow,
                color_primary: (22, 10, 48),
                color_secondary: (110, 26, 130),
                color_accent: (215, 145, 45),
                angle_degrees: 90.0,
                speed: 0.65,
                vignette: 0.40,
            },
        },
        BackgroundPreset {
            name: "Golden Glory",
            config: ProceduralBackground {
                style: BackgroundStyle::StarfieldBokeh,
                animation: BackgroundAnimation::FlowingWave,
                color_primary: (32, 18, 12),
                color_secondary: (125, 68, 18),
                color_accent: (245, 195, 75),
                angle_degrees: 120.0,
                speed: 0.6,
                vignette: 0.35,
            },
        },
        BackgroundPreset {
            name: "Emerald Grace",
            config: ProceduralBackground {
                style: BackgroundStyle::AuroraMesh,
                animation: BackgroundAnimation::AuroraDrift,
                color_primary: (8, 34, 30),
                color_secondary: (18, 95, 78),
                color_accent: (95, 210, 165),
                angle_degrees: 145.0,
                speed: 0.65,
                vignette: 0.35,
            },
        },
        BackgroundPreset {
            name: "Crimson Cross",
            config: ProceduralBackground {
                style: BackgroundStyle::RadialGlow,
                animation: BackgroundAnimation::BreathingGlow,
                color_primary: (38, 8, 16),
                color_secondary: (135, 20, 42),
                color_accent: (230, 110, 85),
                angle_degrees: 90.0,
                speed: 0.6,
                vignette: 0.42,
            },
        },
        BackgroundPreset {
            name: "Oceanic Worship",
            config: ProceduralBackground {
                style: BackgroundStyle::LinearGradient,
                animation: BackgroundAnimation::FlowingWave,
                color_primary: (8, 24, 52),
                color_secondary: (16, 78, 138),
                color_accent: (56, 185, 225),
                angle_degrees: 160.0,
                speed: 0.75,
                vignette: 0.30,
            },
        },
    ]
}
