//! The command that starts this very Kumi, for the panel to show. "kumi" alone can be another program: a checkout's build
//! isn't on the PATH, and an older Kumi that is knows no --panel.
use std::path::Path;

/// The command that serves the panel with this Kumi, as it is typed in a terminal.
pub fn start(home: &Path) -> String {
    let installed = std::env::var("KUMI_INSTALLED").is_ok_and(|value| value == "1");
    of(installed, home, std::env::current_exe().ok().as_deref(), cfg!(windows))
}

/// The command that signs this Kumi in to a service, as it is typed in a terminal: it asks which, or takes its id after it.
pub fn login(home: &Path) -> String {
    let start = start(home);
    format!("{} login", start.strip_suffix(" --panel").unwrap_or(&start))
}

/// An installed Kumi is started by its launcher, whose place an update keeps; any other by its own executable.
fn of(installed: bool, home: &Path, executable: Option<&Path>, windows: bool) -> String {
    let launcher = home.join("bin").join(if windows { "kumi.cmd" } else { "kumi" });
    let program = if installed { Some(launcher.as_path()) } else { executable };
    let typed = program.map(|path| typed(&path.display().to_string(), windows));
    format!("{} --panel", typed.as_deref().unwrap_or("kumi"))
}

/// A program's path as it is typed to run it, whatever is in it. On Windows that is PowerShell's way.
fn typed(path: &str, windows: bool) -> String {
    if !windows {
        return crate::install::typed(path);
    }
    if path.chars().all(|c| c.is_alphanumeric() || r":\/._-".contains(c)) {
        path.into()
    } else {
        format!("& '{}'", path.replace('\'', "''"))
    }
}

/// `text` as a page's words, whatever is in it.
pub fn as_text(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_runs_the_kumi_that_says_it() {
        let home = Path::new("/Users/jo/.kumi");
        let built = Path::new("/Users/jo/KUMIJAY/target/release/kumi");
        assert_eq!(of(false, home, Some(built), false), "/Users/jo/KUMIJAY/target/release/kumi --panel");
        assert_eq!(of(true, home, Some(Path::new("/Users/jo/.kumi/app/kumi")), false), "/Users/jo/.kumi/bin/kumi --panel");
        assert_eq!(of(false, home, None, false), "kumi --panel");
    }

    #[test]
    fn a_path_with_anything_in_it_is_one_word_to_a_shell() {
        for path in ["/My Music/kumi", "/it's/kumi", "/a\"b/kumi", "/$HOME/`id`/kumi", "/a;b&c/kumi", "/<b>/kumi", "/é/kumi", "/a\\b/kumi"]
        {
            let command = of(false, Path::new("/"), Some(Path::new(path)), false);
            #[cfg(unix)]
            {
                let words = std::process::Command::new("/bin/sh").args(["-c", &format!("printf '%s\\n' {command}")]).output().unwrap();
                assert_eq!(String::from_utf8_lossy(&words.stdout), format!("{path}\n--panel\n"), "{command}");
            }
            let _ = command;
        }
        assert_eq!(typed(r"C:\Kumi\kumi.exe", true), r"C:\Kumi\kumi.exe");
        assert_eq!(typed(r"C:\Jo's Music\kumi.exe", true), r"& 'C:\Jo''s Music\kumi.exe'");
    }

    #[test]
    fn a_path_is_words_on_the_page() {
        assert_eq!(as_text("'/<img src=x onerror=a()>&amp;/kumi'"), "'/&lt;img src=x onerror=a()&gt;&amp;amp;/kumi'");
    }
}
