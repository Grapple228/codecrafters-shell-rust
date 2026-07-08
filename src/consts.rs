pub const PATH_SEPARATOR: char = if cfg!(target_os = "windows") {
    ';'
} else {
    ':'
};
