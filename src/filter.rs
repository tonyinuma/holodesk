//! Searches only the current, already-authorized catalog. No global input,
//! file index, usage log, network access or collection while the view is closed.
use crate::capture::Target;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Profile {
    #[default]
    All,
    Work,
    Web,
    Chat,
    Front,
}

impl Profile {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Work,
            Self::Work => Self::Web,
            Self::Web => Self::Chat,
            Self::Chat => Self::Front,
            Self::Front => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todas",
            Self::Work => "Trabajo",
            Self::Web => "Navegadores",
            Self::Chat => "Comunicación",
            Self::Front => "Al frente",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Category {
    Code,
    Docs,
    Browser,
    Chat,
    Other,
    Leisure,
}

fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            Some(match c {
                'á' | 'à' | 'â' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ñ' => 'n',
                '\u{0300}'..='\u{0308}' => return None,
                _ => c,
            })
        })
        .collect()
}

fn category(exe: &str) -> Category {
    use Category::*;
    match exe.strip_suffix(".exe").unwrap_or(exe) {
        "code" | "code - insiders" | "devenv" | "cursor" | "codex" | "idea64" | "pycharm64"
        | "webstorm64" | "rider64" | "rustrover64" | "studio64" | "windowsterminal" | "cmd"
        | "pwsh" | "powershell" | "conhost" | "alacritty" | "sublime_text" | "notepad++"
        | "wezterm-gui" | "windsurf" | "zed" => Code,
        "winword" | "excel" | "powerpnt" | "onenote" | "notepad" | "obsidian" | "notion"
        | "soffice.bin" | "acrobat" | "acrord32" | "sumatrapdf" => Docs,
        "msedge" | "chrome" | "firefox" | "brave" | "vivaldi" | "opera" | "arc" | "zen"
        | "librewolf" | "chromium" | "waterfox" => Browser,
        "slack" | "teams" | "ms-teams" | "discord" | "outlook" | "olk" | "zoom" | "whatsapp"
        | "telegram" | "signal" | "thunderbird" | "webex" => Chat,
        "spotify" | "vlc" | "steam" | "steamwebhelper" | "epicgameslauncher" | "battle.net"
        | "music.ui" | "wmplayer" | "netflix" | "xboxpcapp" => Leisure,
        _ => Other,
    }
}

pub struct Entry {
    pub target: Target,
    pub title: String,
    pub app: String,
    terms: String,
    category: Category,
    chat: bool,
    leisure: bool,
}

impl Entry {
    fn matches(&self, word: &str) -> bool {
        // Ignore the common process suffix unless the user types a dot.
        let haystack = if word.contains('.') {
            &self.terms
        } else {
            self.terms.strip_suffix(".exe").unwrap_or(&self.terms)
        };
        haystack.contains(word)
    }

    pub fn new(target: Target, title: &str, exe: &str) -> Self {
        let caption = title.to_owned();
        let app = exe.strip_suffix(".exe").unwrap_or(exe).to_owned();
        let exe = fold(exe);
        let title = fold(title);
        let category = category(&exe);
        let web = |names: &[&str]| {
            category == Category::Browser && names.iter().any(|name| title.contains(name))
        };
        Self {
            target,
            title: caption,
            app,
            category,
            chat: category == Category::Chat
                || web(&[
                    "gmail",
                    "whatsapp",
                    "microsoft teams",
                    "slack",
                    "outlook",
                    "google meet",
                    "discord",
                    "telegram",
                ]),
            leisure: category == Category::Leisure
                || web(&["youtube", "spotify", "twitch", "netflix"]),
            terms: format!("{title} {exe}"),
        }
    }
}

#[derive(Default)]
pub struct Search {
    pub profile: Profile,
    pub query: String,
    pub entries: Vec<Entry>,
}

impl Search {
    pub fn append(&mut self, input: &str) -> bool {
        let old = self.query.len();
        let room = 80usize.saturating_sub(self.query.chars().count());
        self.query
            .extend(input.chars().filter(|c| !c.is_control()).take(room));
        self.query.len() > old
    }

    pub fn results(&self, excluded: &[Target]) -> Vec<Target> {
        let query = fold(&self.query);
        let words: Vec<_> = query.split_whitespace().collect();
        let mut candidates = self
            .entries
            .iter()
            .filter(|item| !excluded.contains(&item.target))
            .filter(|item| match self.profile {
                Profile::Work => !item.leisure,
                Profile::Web => item.category == Category::Browser,
                Profile::Chat => item.chat,
                Profile::All | Profile::Front => true,
            })
            .take(if self.profile == Profile::Front {
                crate::scene::PANELS
            } else {
                usize::MAX
            })
            .filter(|item| words.iter().all(|word| item.matches(word)))
            .collect::<Vec<_>>();
        if self.profile == Profile::Work {
            candidates.sort_by_key(|item| item.category);
        }
        candidates.into_iter().map(|item| item.target).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Search {
        let mut search = Search::default();
        for (i, (title, exe)) in [
            ("YouTube", "Chrome.exe"),
            ("Correo · Gmail", "firefox.exe"),
            ("Lista", "Spotify.exe"),
            ("Reunión", "ms-teams.exe"),
            ("Diseño básico", "Obsidian.exe"),
            ("Documentación", "Code.exe"),
            ("PowerShell", "WindowsTerminal.exe"),
            ("Otra ventana", "unknown.exe"),
        ]
        .into_iter()
        .enumerate()
        {
            search
                .entries
                .push(Entry::new(Target::mock(i as isize), title, exe));
        }
        search
    }

    #[test]
    fn a_single_x_does_not_match_every_executable() {
        let mut s = sample();
        s.append("x");
        assert_eq!(s.results(&[]), [Target::mock(1)]);
        s.query = "chrome.exe".into();
        assert_eq!(s.results(&[]), [Target::mock(0)]);
    }

    #[test]
    fn search_matches_across_title_and_process() {
        let mut s = sample();
        assert!(s.append("  OBSI   diseno ba\u{0301}sico  "));
        assert_eq!(s.results(&[]), [Target::mock(4)]);
        assert!(s.results(&[Target::mock(4)]).is_empty());
        s.query = "CODE.EXE documentacion".into();
        assert_eq!(s.results(&[]), [Target::mock(5)]);
        s.query.clear();
        assert!(!s.append("\r\n"));
        assert!(s.append(&"á".repeat(100)));
        assert_eq!(s.query.chars().count(), 80);
        assert!(!s.append("a"));
        assert!(s.results(&[]).is_empty());
    }

    #[test]
    fn profiles_keep_order_within_groups_and_never_revive_exclusions() {
        let mut s = sample();
        for (profile, ids) in [
            (Profile::Work, vec![5, 6, 4, 1, 3, 7]),
            (Profile::Web, vec![0, 1]),
            (Profile::Chat, vec![1, 3]),
            (Profile::Front, vec![0, 1, 2]),
            (Profile::All, (0..8).collect()),
        ] {
            s.profile = s.profile.next();
            assert_eq!(s.profile, profile);
            assert_eq!(
                s.results(&[]),
                ids.into_iter().map(Target::mock).collect::<Vec<_>>()
            );
            assert!(!s.results(&[Target::mock(1)]).contains(&Target::mock(1)));
        }
        s.profile = Profile::Front;
        s.query = "code".into();
        assert!(s.results(&[]).is_empty());
        s.profile = Profile::Work;
        assert_eq!(s.results(&[]), [Target::mock(5)]);
    }
}
