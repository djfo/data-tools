pub fn parse_numeric_shorthand<T: AsRef<str>>(arg: T) -> Result<usize, String> {
    let arg = arg.as_ref();
    if arg.starts_with("-") && arg.len() > 1 && arg[1..].bytes().all(|b| b.is_ascii_digit()) {
        return arg[1..].parse::<usize>().map_err(|e| e.to_string());
    }
    Err(format!("Invalid numeric shorthand: {arg}"))
}
