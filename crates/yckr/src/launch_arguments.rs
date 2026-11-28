pub struct LaunchArguments {
    pub version: Option<String>,
    pub rest: Vec<String>,
}

impl LaunchArguments {
    const LAUNCHER_ONLY: [&'static str; 2] = ["--version", "-v"];

    pub fn parse(args: &[String], flag: &str) -> Result<Self, String> {
        let product = format!("--{flag}");
        let key = format!("--{flag}-version");
        let mut parsed = Self {
            version: None,
            rest: Vec::new(),
        };
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            parsed.take(arg, &product, &key, &mut iter)?;
        }
        Ok(parsed)
    }

    fn take<'a>(
        &mut self,
        arg: &str,
        product: &str,
        key: &str,
        iter: &mut impl Iterator<Item = &'a String>,
    ) -> Result<(), String> {
        if arg == key {
            let value = iter.next().ok_or_else(|| format!("{key} needs a value"))?;
            return self.choose(key, value);
        }
        if let Some(value) = arg
            .strip_prefix(key)
            .and_then(|tail| tail.strip_prefix('='))
        {
            return self.choose(key, value);
        }
        if arg != product && !arg.starts_with(key) && !Self::LAUNCHER_ONLY.contains(&arg) {
            self.rest.push(arg.to_owned());
        }
        Ok(())
    }

    fn choose(&mut self, key: &str, value: &str) -> Result<(), String> {
        if value.is_empty() {
            return Err(format!("{key} needs a value"));
        }
        if self.version.is_none() {
            self.version = Some(value.to_owned());
        }
        Ok(())
    }
}
