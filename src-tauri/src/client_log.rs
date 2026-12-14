use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ClientLogState {
    pub current_zone: Option<String>,
    pub in_hideout_or_town: bool,
    pub detected_character: Option<String>,
}

pub struct ClientLogWatcher {
    offset: u64,
    pub state: ClientLogState,
}

impl ClientLogWatcher {
    pub fn new() -> Self {
        Self {
            offset: 0,
            state: ClientLogState::default(),
        }
    }

    pub fn poll(&mut self, path_opt: Option<&str>) -> ClientLogState {
        let Some(raw_path) = path_opt.filter(|s| !s.trim().is_empty()) else {
            return self.state.clone();
        };
        let path = Path::new(raw_path);
        let Ok(mut file) = File::open(path) else {
            return self.state.clone();
        };
        let Ok(meta) = file.metadata() else {
            return self.state.clone();
        };
        let len = meta.len();

        // On first read, jump near the tail (last 32 KB) so we don't parse multi-GB logs.
        if self.offset == 0 && len > 32_768 {
            self.offset = len - 32_768;
        } else if len < self.offset {
            self.offset = 0;
        }

        if len == self.offset {
            return self.state.clone();
        }

        if file.seek(SeekFrom::Start(self.offset)).is_ok() {
            let mut buf = String::new();
            let mut bytes = Vec::new();
            if file.read_to_end(&mut bytes).is_ok() {
                self.offset += bytes.len() as u64;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                for line in buf.lines() {
                    self.parse_line(line);
                }
            }
        }

        self.state.clone()
    }

    pub fn parse_line(&mut self, line: &str) {
        if let Some(pos) = line.find("You have entered ") {
            let zone = line[pos + "You have entered ".len()..]
                .trim()
                .trim_end_matches('.')
                .to_string();
            let lower = zone.to_ascii_lowercase();
            let hideout = lower.contains("hideout")
                || lower.contains("clearfell encampment")
                || lower.contains("ardura caravan")
                || lower.contains("ziggurat encampment");
            self.state.current_zone = Some(zone);
            self.state.in_hideout_or_town = hideout;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hideout_and_map_zones() {
        let mut w = ClientLogWatcher::new();
        w.parse_line("2026/12/14 10:00:00 [INFO Client 123] : You have entered Limestone Hideout.");
        assert_eq!(w.state.current_zone.as_deref(), Some("Limestone Hideout"));
        assert!(w.state.in_hideout_or_town);

        w.parse_line("2026/12/14 10:05:00 [INFO Client 123] : You have entered Savannah.");
        assert_eq!(w.state.current_zone.as_deref(), Some("Savannah"));
        assert!(!w.state.in_hideout_or_town);
    }
}
