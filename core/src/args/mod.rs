use clap::Parser;

pub struct Args {
    pub aliases: Vec<(String, Vec<String>)>,
    pub numeric_shorthand: Option<String>,
}

impl Args {
    pub fn new() -> Self {
        Args {
            aliases: Vec::new(),
            numeric_shorthand: None,
        }
    }

    pub fn alias(&mut self, alias: &str, replacements: Vec<&str>) -> &mut Self {
        self.aliases.push((
            alias.to_string(),
            replacements.iter().map(|s| s.to_string()).collect(),
        ));
        self
    }

    pub fn numeric_shorthand(&mut self, shorthand: &str) -> &mut Self {
        self.numeric_shorthand = Some(shorthand.to_string());
        self
    }

    pub fn parse<T: Parser>(&self) -> T {
        parse_args(Some(self.aliases.clone()), self.numeric_shorthand.clone())
    }
}

fn parse_args<T: Parser>(
    aliases: Option<Vec<(String, Vec<String>)>>,
    numeric_shorthand: Option<String>,
) -> T {
    let iter = std::env::args();

    let mapped = iter.flat_map(|arg| {
        if let Some(ref aliases) = aliases {
            for (alias, replacements) in aliases {
                if &arg == alias {
                    return replacements.clone();
                }
            }
        }

        if let Some(ref shorthand) = numeric_shorthand
            && let Ok(ref num) = parse_numeric_shorthand(&arg)
        {
            return vec![shorthand.to_string(), num.to_string()];
        }

        vec![arg.clone()]
    });

    T::parse_from(mapped)
}

pub fn parse_numeric_shorthand<T: AsRef<str>>(arg: &T) -> Result<usize, String> {
    let arg = arg.as_ref();
    if arg.starts_with("-") && arg.len() > 1 && arg[1..].bytes().all(|b| b.is_ascii_digit()) {
        return arg[1..].parse::<usize>().map_err(|e| e.to_string());
    }
    Err(format!("Invalid numeric shorthand: {arg}"))
}
