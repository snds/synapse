// The matching model's files, pinned by SHA-256: the one home for them. Only constants live
// here, with no inner doc comment and no `use`, because the app's build script includes this file
// as it is (`include!`) to find the files it ships as resources.

/// The model's folder, in the cache and in the app's resources.
pub const MODEL_DIR: &str = "all-MiniLM-L6-v2-f16";

/// Where the fetch step downloads from: one fixed address, at one pinned revision.
///
/// For now this is the model's own Hugging Face repository (sentence-transformers, Apache-2.0)
/// at commit `1110a243`. It moves to a release asset in snds/synapse once one is published;
/// only this line and [`SOURCE`] change then.
pub const SOURCE_BASE: &str = "https://huggingface.co/sentence-transformers/all-MiniLM-L6-v2/resolve/1110a243fdf4706b3f48f1d95db1a4f5529b4d41/";

/// The files downloaded from [`SOURCE_BASE`], each with its SHA-256.
pub const SOURCE: &[(&str, &str)] = &[
    (
        "config.json",
        "953f9c0d463486b10a6871cc2fd59f223b2c70184f49815e7efbcab5d8908b41",
    ),
    (
        "tokenizer.json",
        "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037",
    ),
    (
        "model.safetensors",
        "53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db",
    ),
];

/// The downloaded weights, made half size (f32 to f16) by the fetch step.
pub const WEIGHTS: &str = "model.f16.safetensors";

/// The files the app ships and the engine loads, each with its SHA-256. The weights are the
/// fetch step's f16 copy, about 45 MB; the conversion gives the same bytes every time.
pub const SHIPPED: &[(&str, &str)] = &[
    (
        "config.json",
        "953f9c0d463486b10a6871cc2fd59f223b2c70184f49815e7efbcab5d8908b41",
    ),
    (
        "tokenizer.json",
        "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037",
    ),
    (
        WEIGHTS,
        "e0d20df3bf952fe167a1d822e435f1d8d7a63f13e1f8c33cc3881ae1d707dfb0",
    ),
];

/// The environment variable naming a folder that holds [`SHIPPED`], ahead of every other place.
pub const DIR_ENV: &str = "SY_EMBED_DIR";
