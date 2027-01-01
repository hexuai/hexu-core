pub fn background_updates_enabled(bench_startup: bool, scripted: bool) -> bool {
    !bench_startup && !scripted
}
