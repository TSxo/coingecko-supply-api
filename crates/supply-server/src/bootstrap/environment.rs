/// The environment to run in, which picks `configuration/<environment>.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// Local development, against `just anvil`.
    Local,

    /// A staging deployment.
    Staging,

    /// A production deployment.
    Production,
}

impl Environment {
    /// Reads the environment from `APP_ENVIRONMENT`, defaulting to
    /// [`Environment::Local`] when the variable is unset.
    ///
    /// # Errors
    ///
    /// Returns an error if `APP_ENVIRONMENT` is set to an unsupported value.
    pub fn from_env() -> anyhow::Result<Self> {
        match std::env::var("APP_ENVIRONMENT") {
            Ok(value) => Self::try_from(value).map_err(anyhow::Error::msg),
            Err(std::env::VarError::NotPresent) => Ok(Self::Local),
            Err(e) => Err(anyhow::Error::new(e).context("Failed to read APP_ENVIRONMENT")),
        }
    }

    /// Returns the environment's name, as used in `APP_ENVIRONMENT` and the
    /// configuration file name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Staging => "staging",
            Self::Production => "production",
        }
    }
}

impl TryFrom<String> for Environment {
    type Error = String;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        match s.to_lowercase().as_str() {
            "local" => Ok(Self::Local),
            "staging" => Ok(Self::Staging),
            "production" => Ok(Self::Production),
            other => Err(format!(
                "{other} is not a supported environment. Use either `local`, `staging`, or `production`"
            )),
        }
    }
}
