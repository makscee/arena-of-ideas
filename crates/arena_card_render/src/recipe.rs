use crate::schema::{CameraPreset, PartRole, PartSpec};
use serde::{Deserialize, Serialize};

/// ============================================================================
/// 6-STAGE MODULAR PORTRAIT CONSTRUCTOR SCHEMA (`PortraitRecipe`)
///
/// Built to be:
/// 1. Declarative & slider-friendly for the in-game Portrait Editor
/// 2. Extensible (each stage is an orthogonal component registry players/mods can extend)
/// 3. Failure-proof for frontier AI agents & deterministic from `seed`
/// 4. Rendered bit-identically in Native Bevy and Browser WASM
/// ============================================================================

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitRecipe {
    /// Master deterministic seed (drives deformers, jitter, particles, glitches)
    #[serde(default = "default_seed")]
    pub seed: u32,
    /// Logical pixel-art cell size on 516x332 aperture (1 = fine, 2 = classic Hollow/Spore dot-art, 3 = chunky PS1)
    #[serde(default = "default_pixel_scale")]
    pub pixel_scale: u8,
    /// Stage 1: Atmospheric background canvas inside aperture
    #[serde(default)]
    pub background: BackgroundSpec,
    /// Stage 2: Base sculptural geometry (archetype generator OR explicit custom parts)
    pub form: FormSpec,
    /// Stage 3: Composable 3D geometry deformers (warped, jagged, fractured)
    #[serde(default)]
    pub deformers: Vec<DeformSpec>,
    /// Stage 4: Pixel-art fill shader, dot-dither style, lighting & rim edges
    #[serde(default)]
    pub material: MaterialSpec,
    /// Stage 5: Mask-aware / subject-anchored signature particle generators
    #[serde(default)]
    pub particles: Vec<ParticleSpec>,
    /// Stage 6: Aperture post-fx & pixel-art corner framing
    #[serde(default)]
    pub post_fx: Vec<PostFxSpec>,
    /// Stage 7: Declarative time modulators — bind time_s (sin/cos/pulse/linear/etc.) to any parameter!
    #[serde(default)]
    pub time_mods: Vec<TimeMod>,
}

fn default_seed() -> u32 { 42 }
fn default_pixel_scale() -> u8 { 2 }
fn default_one() -> f32 { 1.0 }
fn default_half() -> f32 { 0.5 }
fn default_fill() -> f32 { 0.72 }
fn default_light_angle() -> f32 { -42.0 }
fn default_contrast() -> f32 { 1.15 }
fn default_dither() -> f32 { 0.85 }
fn default_true() -> bool { true }

// ----------------------------------------------------------------------------
// STAGE 1: BACKGROUND
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BgKind {
    SolidVoid,
    VoidGrid,      // Hollow signature: subtle technical grid + radial fade
    SporeCorners,  // Spore signature: dark field + faint cellular dust
    SunburstRays,  // Gold signature: dithered cathedral light rays & astrolabe rings
    ScanHorizon,   // Cobalt signature: blueprint arcs, scanlines & coordinate ticks
    EmberRift,     // Crimson signature: jagged diagonal/vertical dithered fissure glow
    VortexWell,    // Violet alt: concentric warped stipple gravity rings
}

impl Default for BgKind {
    fn default() -> Self { Self::VoidGrid }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundSpec {
    #[serde(default)]
    pub kind: BgKind,
    /// Visual strength 0.0..=1.5
    #[serde(default = "default_half")]
    pub intensity: f32,
    /// Pattern spacing / frequency 0.4..=2.5
    #[serde(default = "default_one")]
    pub scale: f32,
    /// Subtle warp / distortion of background lines 0.0..=1.0
    #[serde(default)]
    pub warp: f32,
}

impl Default for BackgroundSpec {
    fn default() -> Self {
        Self { kind: BgKind::VoidGrid, intensity: 0.55, scale: 1.0, warp: 0.0 }
    }
}

// ----------------------------------------------------------------------------
// STAGE 2: BASE GEOMETRY (ABSTRACT ARCHETYPES + CUSTOM PARTS)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchetypeKind {
    // --- Faceted & Smooth 3D Mesh Archetypes ---
    WarpedTorus,     // Hollow-style irregular faceted abyssal ring / halo
    CrystalCluster,  // Spore-style erupting cluster of sharp asymmetric shards
    ShardBurst,      // Explosive radiating angular obsidian/metal splinters
    MonolithStack,   // Fractured hovering altar slabs / broken obelisk
    OrbitalCage,     // Interlocking tilted gyroscopic rings around a glowing core
    JaggedCrown,     // Warped jagged reliquary / horned crest
    FracturedMask,   // Abstract geometric split visage / hollow totem
    SpiralSpire,     // Twisted helical blade / thorn spire
    HourglassRelic,  // Twin inverted faceted cones + floating core
    VoidEye,         // Concentric split crescent plates framing an angular iris
    LatheVessel,     // Smooth turned chalice / amphora / reliquary totem
    // --- Clean Non-Jagged 2.5D / SDF / Organic / Calligraphic / Optical Paradigms ---
    BastionShield,   // Clean 2D SDF Hex/Cathedral Bastion Ward with carved honeycomb & bevel relief (SHIELD Aura!)
    RoseMandorla,    // Clean 2D SDF symmetrical cathedral rose / solar medallion with carved arches
    TwinSlash,       // Sweeping calligraphic dry-brush / forged blade strokes with tapered needle tips
    EnsoScar,        // Broken calligraphic crescent ink-ring & diagonal tension cut
    PhyllotaxisLotus,// Smooth organic golden-angle (137.5°) botanical seed-head / lotus pods
    CoralFrond,      // Smooth metaball organic branching coral / mycelial pods rooted at base
    MachinedArray,   // Precision orthographic architectural modules with clean air gaps & ticks (Cobalt!)
    AstrolabeDial,   // Precision concentric brass/blueprint construction arcs, tangents & crosshair dials
    RidgeMask,       // Stacked occult topographic ridge-profile lines (Joy-Division / Void op-art!)
    EventHorizon,    // Clean negative-space black eclipse disc with gravitationally bent grating & photon ring!
    CustomParts,     // Explicit PartSpec list for hand-authored / agent-authored forms
}

impl Default for ArchetypeKind {
    fn default() -> Self { Self::WarpedTorus }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FormSpec {
    #[serde(default)]
    pub archetype: ArchetypeKind,
    #[serde(default)]
    pub camera: CameraPreset,
    /// Fine editor rotation offsets (degrees)
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub pitch: f32,
    #[serde(default)]
    pub roll: f32,
    /// Target aperture height fill (0.45..=0.86)
    #[serde(default = "default_fill")]
    pub fill: f32,
    /// Element count / detail complexity (3..=18)
    #[serde(default = "default_complexity")]
    pub complexity: u32,
    /// Width/spread vs height proportion (0.4..=1.8)
    #[serde(default = "default_one")]
    pub spread: f32,
    /// Structural asymmetry / irregularity baked into base form (0.0..=1.0)
    #[serde(default = "default_asymmetry")]
    pub asymmetry: f32,
    /// Vertical placement offset inside aperture (-0.25..=0.25, positive moves down to leave room for rising particles!)
    #[serde(default)]
    pub offset_y: f32,
    /// Optional stacked secondary form layers (multi-layer composition: e.g. halo behind mask, core inside cage!)
    #[serde(default)]
    pub extra_layers: Vec<FormLayerSpec>,
    /// Optional explicit custom parts when archetype == CustomParts (or added as extra details)
    #[serde(default)]
    pub parts: Vec<PartSpec>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FormLayerSpec {
    #[serde(default)]
    pub archetype: ArchetypeKind,
    #[serde(default = "default_layer_complexity")]
    pub complexity: u32,
    #[serde(default = "default_one")]
    pub spread: f32,
    #[serde(default = "default_asymmetry")]
    pub asymmetry: f32,
    #[serde(default)]
    pub pos: [f32; 3],
    #[serde(default)]
    pub rot: [f32; 3],
    #[serde(default = "default_layer_scale")]
    pub scale: f32,
    #[serde(default)]
    pub role: PartRole,
    #[serde(default = "default_true")]
    pub deform: bool,
}

fn default_layer_complexity() -> u32 { 8 }
fn default_layer_scale() -> f32 { 0.70 }

fn default_complexity() -> u32 { 9 }
fn default_asymmetry() -> f32 { 0.35 }

// ----------------------------------------------------------------------------
// STAGE 3: 3D GEOMETRY DEFORMERS (PRE-RASTERIZATION DISTORTION STACK)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum DeformSpec {
    /// Quantized 3D vertex displacement — turns smooth shapes into hand-hewn jagged stone/metal
    FacetJitter {
        #[serde(default = "default_jitter")] amount: f32,
        #[serde(default = "default_freq")] freq: f32,
    },
    /// Helical twist around Y or Z axis
    Twist {
        #[serde(default = "default_twist")] angle_deg: f32,
        #[serde(default = "default_axis_y")] axis: String,
    },
    /// Sculptural taper + ominous lean/arc bend
    TaperBend {
        #[serde(default)] taper: f32,
        #[serde(default)] bend_deg: f32,
    },
    /// Tectonic slice-shear fracture: cuts 3D mesh along fault planes and shifts slabs sideways!
    SliceShear {
        #[serde(default = "default_cuts")] cuts: u32,
        #[serde(default = "default_shift")] shift: f32,
        #[serde(default)] angle_deg: f32,
    },
    /// Radial wave / pinch warp (great for organic rings, masks, pulsing voids)
    RadialWarp {
        #[serde(default = "default_warp_amp")] amount: f32,
        #[serde(default = "default_lobes")] lobes: u32,
    },
    /// Deterministically chips away / shrinks scattered peripheral triangles for broken-relic edges
    Crumble {
        #[serde(default = "default_crumble")] amount: f32,
    },
}

fn default_jitter() -> f32 { 0.14 }
fn default_freq() -> f32 { 2.4 }
fn default_twist() -> f32 { 38.0 }
fn default_axis_y() -> String { "y".to_string() }
fn default_cuts() -> u32 { 3 }
fn default_shift() -> f32 { 0.16 }
fn default_warp_amp() -> f32 { 0.16 }
fn default_lobes() -> u32 { 5 }
fn default_crumble() -> f32 { 0.12 }

// ----------------------------------------------------------------------------
// STAGE 4: PIXEL-ART FILL SHADER & DOT-DITHER MATERIAL
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FillShader {
    BayerDots,       // Classic Hollow / Spore ordered 4x4 Bayer + checkerboard dot gradients!
    StippleGrain,    // Stochastic etched-stone stipple dots
    HalftoneCluster, // Bold graphic clustered halftone dot screens (super readable at 210px!)
    CrossHatch,      // Crisp pixel-art directional hatching + dot-dither midtone bridge
    ContourTopo,     // Depth/elevation topographic bands + luminous contour rings
    ObsidianChrome,  // Deep ink-black facets with razor-sharp specular step + coarse dot rim
    Enamel,          // Clean 3-tone graphic enamel relief: flat smooth planes + narrow dither bevel!
    Engrave,         // Banknote / cathedral copperplate line screen following surface flow!
    SoftWax,         // Smooth wrap-lit jade/porcelain with 8x8 Bayer + soft subsurface rim!
    RimVoid,         // Pitch-black negative-space interior with blazing Fresnel grazing rim!
}

impl Default for FillShader {
    fn default() -> Self { Self::BayerDots }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeStyle {
    BrightRim,      // Hollow signature: crisp 1-cell pale highlight silhouette & bright creases
    DarkInk,        // Spore signature: deep black inked creases + subtle lit top-edge
    DoubleEtch,     // Offset bright + shadow engraved bevel edge
    GlowWire,       // Luminous accent wireframe creases over dark dithered facets
    SilhouetteOnly, // Ultra-clean: strokes ONLY the outer silhouette, zero noisy interior lines!
    TopBevelOnly,   // Refined goldsmith look: catches light ONLY along top-left outer silhouette!
    None,
}

impl Default for EdgeStyle {
    fn default() -> Self { Self::BrightRim }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToneMode {
    ColorTinted, // Uses the card's color ramp (Hollow violet-silver, Gold brass, Cobalt steel-blue)
    DarkMineral, // Spore signature: moody dark charcoal/mineral-slate facets with color accents!
    HighContrast,// Stark ink-black & pale highlight engraving with punchy color glow
    InvertedCore,// Dark outer edges with luminous dithered inner core
}

impl Default for ToneMode {
    fn default() -> Self { Self::ColorTinted }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialSpec {
    #[serde(default)]
    pub shader: FillShader,
    #[serde(default)]
    pub edge: EdgeStyle,
    #[serde(default)]
    pub tone: ToneMode,
    /// Light azimuth angle in degrees (-180..=180)
    #[serde(default = "default_light_angle")]
    pub light_angle: f32,
    /// Tone contrast 0.5..=2.0
    #[serde(default = "default_contrast")]
    pub contrast: f32,
    /// Dither band softness / dot transition spread 0.1..=1.5
    #[serde(default = "default_dither")]
    pub dither_spread: f32,
    /// Extra inner facet gradient across each polygon (creates Hollow/Spore curved-dot feel!)
    #[serde(default = "default_true")]
    pub facet_gradient: bool,
}

impl Default for MaterialSpec {
    fn default() -> Self {
        Self {
            shader: FillShader::BayerDots,
            edge: EdgeStyle::BrightRim,
            tone: ToneMode::ColorTinted,
            light_angle: -42.0,
            contrast: 1.15,
            dither_spread: 0.85,
            facet_gradient: true,
        }
    }
}

// ----------------------------------------------------------------------------
// STAGE 5: MASK-AWARE SIGNATURE PARTICLE GENERATORS
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleSpec {
    /// Hollow / Violet signature: swirling logarithmic spiral arms of crisp stipple dots!
    WhirlStipple {
        #[serde(default = "default_arms")] arms: u32,
        #[serde(default = "default_one")] density: f32,
        #[serde(default = "default_swirl_twist")] twist: f32,
        #[serde(default = "default_true")] inner_vortex: bool,
        #[serde(default = "default_one")] speed: f32,
    },
    /// Spore / Emerald signature: chunky pixel-art checkerboard square spores rising on vertical dotted filaments!
    RisingSpores {
        #[serde(default = "default_spore_count")] count: u32,
        #[serde(default = "default_spore_size")] max_size: u32,
        #[serde(default = "default_one")] rise: f32,
        #[serde(default = "default_true")] filaments: bool,
        #[serde(default = "default_one")] speed: f32,
    },
    /// Crimson signature: jagged diagonal ember streaks & glowing angular ash flecks off silhouette edges
    EmberSparks {
        #[serde(default = "default_spark_count")] count: u32,
        #[serde(default = "default_spark_angle")] angle_deg: f32,
        #[serde(default = "default_one")] intensity: f32,
        #[serde(default = "default_one")] speed: f32,
    },
    /// Gold signature: crisp pixel diamond/cross-star motes + sacred orbital dust halo
    GildedMotes {
        #[serde(default = "default_mote_count")] count: u32,
        #[serde(default = "default_orbit_r")] orbit_r: f32,
        #[serde(default = "default_one")] intensity: f32,
        #[serde(default = "default_one")] speed: f32,
    },
    /// Cobalt signature: hollow pixel wireframe squares, telemetry ticks & drifting bit-rain
    DataRain {
        #[serde(default = "default_one")] density: f32,
        #[serde(default = "default_block_size")] block_size: u32,
        #[serde(default = "default_one")] speed: f32,
    },
    /// Universal / Fusion: chunky faceted pixel micro-shards orbiting in a tilted 3D ellipse
    OrbitShards {
        #[serde(default = "default_shard_count")] count: u32,
        #[serde(default = "default_orbit_r")] radius: f32,
        #[serde(default = "default_tilt")] tilt_deg: f32,
        #[serde(default = "default_one")] speed: f32,
    },
    /// SHIELD / Ward signature: incoming dashed projectiles stopping at silhouette edge and reflecting as sharp chevrons!
    DeflectRays {
        #[serde(default = "default_ray_count")] count: u32,
        #[serde(default = "default_one")] intensity: f32,
        #[serde(default = "default_one")] speed: f32,
    },
    /// Cobalt Blueprint signature: precision dimension ticks, callout ticks & ruler markings around bounding box!
    BlueprintTicks {
        #[serde(default = "default_one")] density: f32,
    },
}

fn default_ray_count() -> u32 { 10 }

fn default_arms() -> u32 { 4 }
fn default_swirl_twist() -> f32 { 2.8 }
fn default_spore_count() -> u32 { 11 }
fn default_spore_size() -> u32 { 4 }
fn default_spark_count() -> u32 { 22 }
fn default_spark_angle() -> f32 { -32.0 }
fn default_mote_count() -> u32 { 18 }
fn default_orbit_r() -> f32 { 0.42 }
fn default_block_size() -> u32 { 3 }
fn default_shard_count() -> u32 { 10 }
fn default_tilt() -> f32 { -18.0 }

// ----------------------------------------------------------------------------
// STAGE 6: POST-FX & APERTURE CORNER FRAMING
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum PostFxSpec {
    /// Stippled dither corona radiating outward from the subject silhouette into the void
    DitherHalo {
        #[serde(default = "default_halo_r")] radius: f32,
        #[serde(default = "default_half")] intensity: f32,
    },
    /// Localized horizontal scanline pixel-band shifts (haunted hardware glitch)
    ScanGlitch {
        #[serde(default = "default_glitch_bands")] bands: u32,
        #[serde(default = "default_glitch_shift")] shift_px: i32,
    },
    /// Subtle palette-locked 1-2 cell offset ghost edge
    ChromaticEcho {
        #[serde(default = "default_echo_dx")] dx: i32,
        #[serde(default)] dy: i32,
    },
    /// Crisp pixel-stepped diagonal energy slash cutting across the relic
    SlashGash {
        #[serde(default = "default_half")] y: f32,
        #[serde(default = "default_slope")] slope: f32,
        #[serde(default = "default_gash_w")] thickness: f32,
    },
    /// Coarse Bayer corner vignette nesting portrait into frame
    DitherVignette {
        #[serde(default = "default_half")] strength: f32,
    },
    /// Decorative pixel-art aperture corner framing (unifies portrait & frame!)
    CornerFraming {
        /// spore_debris | hollow_notches | reticle | cathedral_brackets
        #[serde(default = "default_corner_style")] style: String,
        #[serde(default = "default_one")] density: f32,
    },
}

fn default_halo_r() -> f32 { 10.0 }
fn default_glitch_bands() -> u32 { 5 }
fn default_glitch_shift() -> i32 { 5 }
fn default_echo_dx() -> i32 { 2 }
fn default_slope() -> f32 { -0.26 }
fn default_gash_w() -> f32 { 3.0 }
fn default_corner_style() -> String { "spore_debris".to_string() }

/// Validate recipe bounds so neither sliders nor AI agents can break rendering.
pub fn lint_recipe(r: &PortraitRecipe) -> Result<(), Vec<String>> {
    let mut errs = Vec::new();
    if r.pixel_scale < 1 || r.pixel_scale > 4 {
        errs.push(format!("pixel_scale ({}) must be 1..=4", r.pixel_scale));
    }
    if r.form.fill < 0.35 || r.form.fill > 0.90 {
        errs.push(format!("form.fill ({}) must be in [0.35, 0.90]", r.form.fill));
    }
    if r.form.complexity < 2 || r.form.complexity > 24 {
        errs.push(format!("form.complexity ({}) must be in 2..=24", r.form.complexity));
    }
    if r.form.extra_layers.len() > 3 {
        errs.push("at most 3 extra_layers allowed".into());
    }
    if r.deformers.len() > 6 {
        errs.push("at most 6 deformers allowed".into());
    }
    if r.particles.len() > 4 {
        errs.push("at most 4 particle layers allowed".into());
    }
    if r.post_fx.len() > 6 {
        errs.push("at most 6 post_fx allowed".into());
    }
    if r.time_mods.len() > 8 {
        errs.push("at most 8 time_mods allowed".into());
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

// ----------------------------------------------------------------------------
// STAGE 7: DECLARATIVE TIME MODULATORS (BIND time_s TO ANY RECIPE PARAMETER)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveKind {
    /// sin(t * speed + phase) in [-1, 1]
    Sin,
    /// cos(t * speed + phase) in [-1, 1]
    Cos,
    /// 0.5 - 0.5 * cos(t * speed + phase) in [0, 1] (starts cleanly at 0 when t=0, phase=0)
    Sin01,
    /// (0.5 - 0.5 * cos(t * speed + phase))^3 in [0, 1] (sharp rhythmic glint / heartbeat)
    Pulse,
    /// Linear triangle ping-pong in [-1, 1]
    Triangle,
    /// Repeating ramp in [0, 1]
    Saw,
    /// Continuous linear ramp: t * speed + phase (ideal for steady rotation or sweeping light!)
    Linear,
    /// Quantized stepped wave in [-1, 1] (mechanical ticks / occult stutter)
    Step,
}

impl Default for WaveKind {
    fn default() -> Self { Self::Sin }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModTarget {
    BgIntensity,
    BgScale,
    BgWarp,
    FormYaw,
    FormPitch,
    FormRoll,
    FormFill,
    FormSpread,
    FormAsymmetry,
    FormOffsetY,
    Layer2Scale,
    Layer2RotX,
    Layer2RotY,
    Layer2RotZ,
    Layer2PosY,
    DeformJitter,
    DeformTwist,
    DeformShear,
    DeformRadialWarp,
    DeformBend,
    DeformCrumble,
    LightAngle,
    Contrast,
    DitherSpread,
    ParticleStrength,
    ParticleSpeed,
    HaloRadius,
    HaloIntensity,
    SlashY,
    VignetteStrength,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TimeMod {
    pub target: ModTarget,
    #[serde(default)]
    pub wave: WaveKind,
    /// Time multiplier (radians/sec for periodic waves; units/sec for linear)
    #[serde(default = "default_one")]
    pub speed: f32,
    /// Amplitude multiplier added to the base recipe parameter
    #[serde(default = "default_mod_amp")]
    pub amp: f32,
    /// Phase offset in radians
    #[serde(default)]
    pub phase: f32,
    /// Constant bias added to raw wave output before multiplying by `amp`
    #[serde(default)]
    pub offset: f32,
}

fn default_mod_amp() -> f32 { 1.0 }

#[inline]
pub fn eval_wave(wave: WaveKind, time_s: f32, speed: f32, phase: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let x = time_s * speed + phase;
    let x0 = phase;
    // Subtract value at t=0 so EVERY wave starts at exactly 0.0 (zero frame-1 snap!)
    match wave {
        WaveKind::Sin => x.sin() - x0.sin(),
        WaveKind::Cos => x.cos() - x0.cos(),
        WaveKind::Sin01 => (0.5 - 0.5 * x.cos()) - (0.5 - 0.5 * x0.cos()),
        WaveKind::Pulse => {
            let u = 0.5 - 0.5 * x.cos();
            let u0 = 0.5 - 0.5 * x0.cos();
            u * u * u - u0 * u0 * u0
        }
        WaveKind::Triangle => (2.0 / PI) * (x.sin().asin() - x0.sin().asin()),
        WaveKind::Saw => ((time_s * speed) / TAU).rem_euclid(1.0),
        WaveKind::Linear => time_s * speed,
        WaveKind::Step => ((x.sin() * 3.0).round() - (x0.sin() * 3.0).round()) / 3.0,
    }
}

impl PortraitRecipe {
    /// Evaluates all `time_mods` onto a cloned recipe for the given `time_s`.
    /// At `time_s == 0.0` (or with no modulators), returns the exact base recipe untouched.
    pub fn evaluate_at(&self, time_s: f32) -> PortraitRecipe {
        let mut r = self.clone();
        if time_s == 0.0 || self.time_mods.is_empty() {
            return r;
        }
        for m in &self.time_mods {
            let w = eval_wave(m.wave, time_s, m.speed, m.phase);
            let delta = (w + m.offset) * m.amp;
            match m.target {
                ModTarget::BgIntensity => {
                    r.background.intensity = (r.background.intensity + delta).clamp(0.0, 1.5);
                }
                ModTarget::BgScale => {
                    r.background.scale = (r.background.scale + delta).clamp(0.4, 2.5);
                }
                ModTarget::BgWarp => {
                    r.background.warp = (r.background.warp + delta).clamp(0.0, 1.0);
                }
                ModTarget::FormYaw => {
                    r.form.yaw += delta;
                }
                ModTarget::FormPitch => {
                    r.form.pitch += delta;
                }
                ModTarget::FormRoll => {
                    r.form.roll += delta;
                }
                ModTarget::FormFill => {
                    r.form.fill = (r.form.fill + delta).clamp(0.36, 0.89);
                }
                ModTarget::FormSpread => {
                    r.form.spread = (r.form.spread + delta).clamp(0.45, 1.75);
                }
                ModTarget::FormAsymmetry => {
                    r.form.asymmetry = (r.form.asymmetry + delta).clamp(0.0, 1.0);
                }
                ModTarget::FormOffsetY => {
                    r.form.offset_y = (r.form.offset_y + delta).clamp(-0.24, 0.24);
                }
                ModTarget::Layer2Scale => {
                    if let Some(l2) = r.form.extra_layers.first_mut() {
                        l2.scale = (l2.scale + delta).clamp(0.25, 1.75);
                    }
                }
                ModTarget::Layer2RotX => {
                    if let Some(l2) = r.form.extra_layers.first_mut() { l2.rot[0] += delta; }
                }
                ModTarget::Layer2RotY => {
                    if let Some(l2) = r.form.extra_layers.first_mut() { l2.rot[1] += delta; }
                }
                ModTarget::Layer2RotZ => {
                    if let Some(l2) = r.form.extra_layers.first_mut() { l2.rot[2] += delta; }
                }
                ModTarget::Layer2PosY => {
                    if let Some(l2) = r.form.extra_layers.first_mut() {
                        l2.pos[1] = (l2.pos[1] + delta).clamp(-0.6, 0.6);
                    }
                }
                ModTarget::DeformJitter => {
                    if let Some(DeformSpec::FacetJitter { amount, .. }) = r.deformers.iter_mut().find(|d| matches!(d, DeformSpec::FacetJitter { .. })) {
                        *amount = (*amount + delta).clamp(0.0, 0.35);
                    } else if delta.abs() > 1e-4 {
                        r.deformers.push(DeformSpec::FacetJitter { amount: delta.clamp(0.0, 0.35), freq: 2.4 });
                    }
                }
                ModTarget::DeformTwist => {
                    if let Some(DeformSpec::Twist { angle_deg, .. }) = r.deformers.iter_mut().find(|d| matches!(d, DeformSpec::Twist { .. })) {
                        *angle_deg = (*angle_deg + delta).clamp(-140.0, 140.0);
                    } else if delta.abs() > 1e-4 {
                        r.deformers.push(DeformSpec::Twist { angle_deg: delta.clamp(-140.0, 140.0), axis: "y".into() });
                    }
                }
                ModTarget::DeformShear => {
                    if let Some(DeformSpec::SliceShear { shift, .. }) = r.deformers.iter_mut().find(|d| matches!(d, DeformSpec::SliceShear { .. })) {
                        *shift = (*shift + delta).clamp(0.0, 0.35);
                    } else if delta.abs() > 1e-4 {
                        r.deformers.push(DeformSpec::SliceShear { cuts: 4, shift: delta.clamp(0.0, 0.35), angle_deg: 16.0 });
                    }
                }
                ModTarget::DeformRadialWarp => {
                    if let Some(DeformSpec::RadialWarp { amount, .. }) = r.deformers.iter_mut().find(|d| matches!(d, DeformSpec::RadialWarp { .. })) {
                        *amount = (*amount + delta).clamp(0.0, 0.38);
                    } else if delta.abs() > 1e-4 {
                        r.deformers.push(DeformSpec::RadialWarp { amount: delta.clamp(0.0, 0.38), lobes: 3 });
                    }
                }
                ModTarget::DeformBend => {
                    if let Some(DeformSpec::TaperBend { bend_deg, .. }) = r.deformers.iter_mut().find(|d| matches!(d, DeformSpec::TaperBend { .. })) {
                        *bend_deg = (*bend_deg + delta).clamp(-60.0, 60.0);
                    } else if delta.abs() > 1e-4 {
                        r.deformers.push(DeformSpec::TaperBend { taper: 0.0, bend_deg: delta.clamp(-60.0, 60.0) });
                    }
                }
                ModTarget::DeformCrumble => {
                    if let Some(DeformSpec::Crumble { amount }) = r.deformers.iter_mut().find(|d| matches!(d, DeformSpec::Crumble { .. })) {
                        *amount = (*amount + delta).clamp(0.0, 0.35);
                    } else if delta.abs() > 1e-4 {
                        r.deformers.push(DeformSpec::Crumble { amount: delta.clamp(0.0, 0.35) });
                    }
                }
                ModTarget::LightAngle => {
                    r.material.light_angle += delta;
                }
                ModTarget::Contrast => {
                    r.material.contrast = (r.material.contrast + delta).clamp(0.55, 1.95);
                }
                ModTarget::DitherSpread => {
                    r.material.dither_spread = (r.material.dither_spread + delta).clamp(0.18, 1.45);
                }
                ModTarget::ParticleStrength => {
                    if let Some(p) = r.particles.first_mut() {
                        match p {
                            ParticleSpec::WhirlStipple { density, .. } => *density = (*density + delta).clamp(0.2, 2.2),
                            ParticleSpec::RisingSpores { rise, .. } => *rise = (*rise + delta).clamp(0.4, 1.8),
                            ParticleSpec::EmberSparks { intensity, .. } => *intensity = (*intensity + delta).clamp(0.3, 1.8),
                            ParticleSpec::GildedMotes { intensity, .. } => *intensity = (*intensity + delta).clamp(0.3, 1.8),
                            ParticleSpec::DataRain { density, .. } => *density = (*density + delta).clamp(0.3, 2.2),
                            ParticleSpec::OrbitShards { radius, .. } => *radius = (*radius + delta).clamp(0.15, 0.85),
                            ParticleSpec::DeflectRays { intensity, .. } => *intensity = (*intensity + delta).clamp(0.3, 1.8),
                            ParticleSpec::BlueprintTicks { density } => *density = (*density + delta).clamp(0.4, 2.0),
                        }
                    }
                }
                ModTarget::ParticleSpeed => {
                    if let Some(p) = r.particles.first_mut() {
                        match p {
                            ParticleSpec::WhirlStipple { speed, .. }
                            | ParticleSpec::RisingSpores { speed, .. }
                            | ParticleSpec::EmberSparks { speed, .. }
                            | ParticleSpec::GildedMotes { speed, .. }
                            | ParticleSpec::DataRain { speed, .. }
                            | ParticleSpec::OrbitShards { speed, .. }
                            | ParticleSpec::DeflectRays { speed, .. } => {
                                *speed = (*speed + delta).clamp(-3.0, 3.0);
                            }
                            ParticleSpec::BlueprintTicks { .. } => {}
                        }
                    }
                }
                ModTarget::HaloRadius => {
                    if let Some(PostFxSpec::DitherHalo { radius, .. }) = r.post_fx.iter_mut().find(|f| matches!(f, PostFxSpec::DitherHalo { .. })) {
                        *radius = (*radius + delta).clamp(2.0, 22.0);
                    }
                }
                ModTarget::HaloIntensity => {
                    if let Some(PostFxSpec::DitherHalo { intensity, .. }) = r.post_fx.iter_mut().find(|f| matches!(f, PostFxSpec::DitherHalo { .. })) {
                        *intensity = (*intensity + delta).clamp(0.05, 1.5);
                    }
                }
                ModTarget::SlashY => {
                    if let Some(PostFxSpec::SlashGash { y, .. }) = r.post_fx.iter_mut().find(|f| matches!(f, PostFxSpec::SlashGash { .. })) {
                        *y = (*y + delta).clamp(0.15, 0.85);
                    }
                }
                ModTarget::VignetteStrength => {
                    if let Some(PostFxSpec::DitherVignette { strength }) = r.post_fx.iter_mut().find(|f| matches!(f, PostFxSpec::DitherVignette { .. })) {
                        *strength = (*strength + delta).clamp(0.0, 1.2);
                    }
                }
            }
        }
        r
    }
}
