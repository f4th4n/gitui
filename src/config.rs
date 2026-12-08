use anyhow::Result;
use serde::Deserialize;
use std::{fs::File, io::Read, path::Path};

/// default lines to move per mouse wheel step
const DEFAULT_MOUSE_SCROLL_LINES: usize = 3;

/// general settings, read from `config.ron` in the gitui config dir.
/// any missing key uses its default value.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
	/// use real mouse scrolling and click. on by default,
	/// set `false` to turn off.
	/// when on, normal text select in the terminal needs shift+drag.
	pub mouse: bool,
	/// how many lines one mouse wheel step moves
	pub mouse_scroll_lines: usize,
}

impl Default for Config {
	fn default() -> Self {
		Self {
			mouse: true,
			mouse_scroll_lines: DEFAULT_MOUSE_SCROLL_LINES,
		}
	}
}

impl Config {
	/// load from `path`. missing file means default config.
	pub fn init(path: &Path) -> Result<Self> {
		if !path.exists() {
			return Ok(Self::default());
		}

		let mut file = File::open(path)?;
		let mut text = String::new();
		file.read_to_string(&mut text)?;

		Self::parse(&text)
	}

	fn parse(text: &str) -> Result<Self> {
		let mut config: Self = ron::from_str(text)?;
		// 0 lines would make the wheel do nothing
		config.mouse_scroll_lines = config.mouse_scroll_lines.max(1);
		Ok(config)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn test_empty_uses_defaults() {
		assert_eq!(Config::parse("()").unwrap(), Config::default());
	}

	#[test]
	fn test_mouse_on_by_default() {
		assert!(Config::default().mouse);
	}

	#[test]
	fn test_partial() {
		let config = Config::parse("(mouse: false)").unwrap();
		assert!(!config.mouse);
		assert_eq!(
			config.mouse_scroll_lines,
			DEFAULT_MOUSE_SCROLL_LINES
		);
	}

	#[test]
	fn test_full() {
		let config =
			Config::parse("(mouse: false, mouse_scroll_lines: 5)")
				.unwrap();
		assert!(!config.mouse);
		assert_eq!(config.mouse_scroll_lines, 5);
	}

	#[test]
	fn test_zero_lines_becomes_one() {
		let config =
			Config::parse("(mouse_scroll_lines: 0)").unwrap();
		assert_eq!(config.mouse_scroll_lines, 1);
	}

	#[test]
	fn test_unknown_key_is_error() {
		assert!(Config::parse("(mousee: true)").is_err());
	}

	#[test]
	fn test_missing_file_uses_defaults() {
		let config =
			Config::init(Path::new("/does/not/exist/config.ron"))
				.unwrap();
		assert_eq!(config, Config::default());
	}
}
