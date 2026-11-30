use tachyon_contracts::LauncherFlags;

pub struct LaunchArguments {
    pub version: Option<String>,
    pub quiet: bool,
    pub rest: Vec<String>,
}

impl LaunchArguments {
    pub fn parse(args: &[String], flag: &str) -> Result<Self, String> {
        let product = format!("--{flag}");
        let key = format!("--{flag}-version");
        let mut parsed = Self {
            version: None,
            quiet: false,
            rest: Vec::new(),
        };
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            parsed.take(arg, &product, &key, &mut iter)?;
        }
        Ok(parsed)
    }

    pub fn command(&self) -> Option<&str> {
        self.rest.first().map(String::as_str)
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
        self.keep(arg, product, key);
        Ok(())
    }

    fn keep(&mut self, arg: &str, product: &str, key: &str) {
        if arg == LauncherFlags::QUIET {
            self.quiet = true;
            return;
        }
        if arg != product && !arg.starts_with(key) {
            self.rest.push(arg.to_owned());
        }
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
