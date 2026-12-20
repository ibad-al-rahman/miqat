pub type TimeAdjustment = miqat::TimeAdjustment;

/// Per-prayer offsets in minutes. Every field defaults to 0, so callers only
/// pass the prayers they want to shift.
#[uniffi::remote(Record)]
pub struct TimeAdjustment {
    #[uniffi(default = 0)]
    pub fajr: i64,
    #[uniffi(default = 0)]
    pub sunrise: i64,
    #[uniffi(default = 0)]
    pub dhuhr: i64,
    #[uniffi(default = 0)]
    pub asr: i64,
    #[uniffi(default = 0)]
    pub maghrib: i64,
    #[uniffi(default = 0)]
    pub ishaa: i64,
}
