const CONFIG_KEY: &str = "perfectionist::demo";

struct Config {
    /// How many.
    count: usize,
    /// Which mode.
    mode: Mode,
    /// How far.
    limits: Limits,
}

enum Mode {
    /// Quickly.
    Fast,
    /// Carefully.
    Slow,
}

struct Limits {
    /// How deep.
    depth: usize,
}
