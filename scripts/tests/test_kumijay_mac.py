"""scripts/kumijay-mac.sh: homes and checkouts of their own in a temporary folder, and stand-ins for cargo, the Kumi it
builds and the programs that say what the computer is. Each run is made with every POSIX shell here.

    python3 -m unittest discover -s scripts/tests -p test_kumijay_mac.py
"""
import contextlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# By what each is, as sh is dash or bash on some systems.
SHELLS = list({os.path.realpath(found): [found, *options] for name, *options in (["sh"], ["dash"], ["bash", "--posix"])
               if (found := shutil.which(name))}.values())

# A Kumi whose devices in the User Library say which build they are from; it answers in the real one's words.
KUMI = """#!/bin/sh
[ "$1" = --version ] && { echo "Kumi 1.0.0"; exit 0; }
[ "$*" = "panel device --install" ] || { echo "started: $*"; exit 0; }
[ -d "$HOME/Library" ] || { echo "Kumi couldn't find Live's User Library on this computer, so it left them."; exit 0; }
[ -w "$HOME/Library" ] || { echo "Kumi couldn't put both devices in your User Library." >&2; exit 1; }
put= had=
for device in "Kumi Panel:PANEL" "Kumi Panel Strip:STRIP"; do
  file="$HOME/Library/${device%:*}"
  if [ "$(cat "$file" 2>/dev/null)" = "${device#*:}" ]; then had="${had:+$had and }${device%:*}"
  else echo "${device#*:}" > "$file"; put="${put:+$put and }${device%:*}"; fi
done
if [ -z "$had" ]; then echo "Kumi put $put in your User Library: $HOME/Library/Kumi/Audio Effects."
elif [ -z "$put" ]; then echo "Kumi already had $had in your User Library: $HOME/Library/Kumi/Audio Effects."
else echo "Kumi put $put in your User Library: $HOME/Library/Kumi/Audio Effects. It already had $had there."; fi
"""
CARGO = """#!/bin/sh
echo "cargo $*" >> "$HOME/cargo.log"
mkdir -p target/release
[ "${BUILD:-}" != half ] || { echo new > target/release/bridge; chmod 755 target/release/bridge; }
case "${BUILD:-}" in fail|half) echo "error: could not compile"; exit 101 ;; esac
cp "$HOME/next-kumi" target/release/kumi.new; chmod 755 target/release/kumi.new; mv target/release/kumi.new target/release/kumi
"""


@unittest.skipIf(os.name == "nt", "kumijay-mac.sh is for macOS")
class KumijayMac(unittest.TestCase):
    @contextlib.contextmanager
    def new_home(self, shell, folder="KUMIJAY"):
        """A home for one run or more with `shell`, with a checkout in it."""
        with tempfile.TemporaryDirectory(prefix="kumijay-mac-") as root:
            self.shell, self.home = shell, Path(root).resolve() / "home"
            self.checkout, self.rc = self.home / folder, self.home / ".zshrc"
            (self.checkout / "scripts").mkdir(parents=True)
            (self.checkout / "crates/kumi").mkdir(parents=True)
            shutil.copy(ROOT / "scripts/kumijay-mac.sh", self.checkout / "scripts")
            (self.checkout / "Cargo.lock").touch()
            (self.checkout / "crates/kumi/Cargo.toml").touch()
            (self.home / "Library").mkdir()
            self.program("cargo", CARGO)
            self.program("xcode-select", "#!/bin/sh\necho /tools\n")
            self.program("pgrep", "#!/bin/sh\nexit 1\n")
            self.program("python3", "#!/bin/sh\n[ \"$*\" = '-c import tomllib' ]\n")
            self.program("df", "#!/bin/sh\nprintf 'Filesystem 1024-blocks Used Available\\n/dev/x 1 1 9000000\\n'\n")
            self.next()
            yield

    def program(self, name, text):
        path = self.home / ".cargo/bin" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(0o755)

    def next(self, panel="1", strip="1"):
        """What cargo builds from now on."""
        (self.home / "next-kumi").write_text(KUMI.replace("PANEL", panel).replace("STRIP", strip))

    def run_it(self, code=0, **env):
        done = subprocess.run([*self.shell, str(self.checkout / "scripts/kumijay-mac.sh")], cwd="/", capture_output=True, text=True,
                              env={"HOME": str(self.home), "PATH": "/usr/bin:/bin", "LC_ALL": "C", "SHELL": "/bin/zsh", **env})
        self.assertEqual(done.returncode, code, done.stdout + done.stderr)
        self.assertEqual("ready: Kumi" in done.stdout, code == 0)
        return done.stdout + done.stderr

    def alias(self, start=None):
        return f'alias kumijay="{start or self.checkout}/target/release/kumi --panel"\n'

    def test_a_first_install_then_the_same_again_then_an_update(self):
        for shell in SHELLS:
            with self.new_home(shell):
                said = self.run_it()
                self.assertEqual(self.rc.read_text(), self.alias())
                self.assertIn("     kumijay\n", said)
                self.assertIn("Kumi's devices are new, or have changed", said)
                self.assertEqual((self.home / "cargo.log").read_text(),
                                 f"cargo build --release --workspace --locked --target-dir {self.checkout}/target\n")
                said = self.run_it()
                self.assertEqual(self.rc.read_text(), self.alias())
                self.assertIn("kumijay is there already", said)
                self.assertIn("The ones on your tracks can stay", said)
                self.assertIn("doesn't read ~/.zshrc", self.run_it(SHELL="/bin/bash"))
                self.next(strip="2")
                said = self.run_it()
                self.assertIn("Kumi Panel is the same as before", said)
                self.assertIn("Kumi Panel Strip has changed", said)
                self.next(panel="2", strip="2")
                said = self.run_it()
                self.assertIn("Kumi Panel has changed", said)
                self.assertIn("Kumi Panel Strip is the same as before", said)
                self.assertEqual(self.rc.read_text(), self.alias())

    def test_it_stops_before_changing_anything(self):
        cases = {"Kumi is running": ("pgrep", "#!/bin/sh\n[ \"$*\" = '-x kumi' ]\n"),
                 "command line tools are missing": ("xcode-select", "#!/bin/sh\nexit 2\n"),
                 "Rust is missing": ("cargo", None),
                 "Less than 8 GB": ("df", "#!/bin/sh\nprintf 'Filesystem 1024-blocks Used Available\\n/dev/x 1 1 7999999\\n'\n")}
        for words, (name, text) in cases.items():
            for shell in SHELLS:
                with self.new_home(shell):
                    self.program(name, text or "")
                    if text is None:
                        (self.home / ".cargo/bin" / name).unlink()
                        if shutil.which(name, path="/usr/bin:/bin"):
                            self.skipTest(f"{name} is one of the system's here")
                    self.assertIn(words, self.run_it(code=1))
                    self.assertFalse(self.rc.exists() or (self.checkout / "target").exists() or (self.home / "cargo.log").exists())

    def test_a_failed_build_says_what_became_of_the_kumi_that_was_there(self):
        for shell in SHELLS:
            with self.new_home(shell):
                self.assertIn("There is no Kumi here that starts", self.run_it(code=1, BUILD="fail"))
                self.assertFalse(self.rc.exists())
                self.run_it()
                self.assertIn("The Kumi you had is still in place, and it starts", self.run_it(code=1, BUILD="fail"))
                self.assertIn("Some of its programs are new already", self.run_it(code=1, BUILD="half"))

    def test_devices_that_have_no_place_or_cant_be_put_there(self):
        for shell in SHELLS:
            with self.new_home(shell):
                (self.home / "Library").rmdir()
                self.assertIn("3. Put Kumi's devices in your User Library", self.run_it())
        for shell in SHELLS:
            with self.new_home(shell):
                if os.geteuid() == 0:
                    self.skipTest("root writes everywhere")
                (self.home / "Library").chmod(0o555)
                self.assertIn("Kumi is built, but its devices", self.run_it(code=1))
                (self.home / "Library").chmod(0o755)

    def test_the_first_time_step_is_there_until_the_bridge_is_in_live(self):
        def bridge(said):
            """What the closing steps say of the bridge, with the command that puts it in Live before the first step."""
            for state, words in (("missing", "Its bridge isn't in Live yet"), ("unknown", "this script couldn't tell")):
                if words in said:
                    steps = said[said.index(words):]
                    self.assertIn(f"\n     KUMI_NO_UPDATE_CHECK=1 '{self.checkout}/target/release/kumi'\n", steps[:steps.index("1. Start Kumi")])
                    return state
            self.assertNotIn("KUMI_NO_UPDATE_CHECK", said)
            return "there"

        for shell in SHELLS:
            with self.new_home(shell, "My Kumi"):
                self.assertEqual(bridge(self.run_it()), "missing")
                reference = self.home / "Library/Remote Scripts/AbletonMcpBridge/bridge-reference.json"
                reference.parent.mkdir(parents=True)
                config = self.home / "bridge config.json"
                reference.write_text(json.dumps({"config": str(config)}))
                self.assertEqual(bridge(self.run_it()), "missing", "Kumi doesn't take one whose configuration is gone either")
                config.touch()
                for _ in range(2):  # with devices that are new, then with the same ones
                    self.assertEqual(bridge(self.run_it()), "there")
                    self.next(panel="2")
                self.assertEqual(bridge(self.run_it(KUMI_REMOTE_SCRIPTS_DIR="/nowhere")), "missing")
                reference.write_text("{")
                self.assertEqual(bridge(self.run_it()), "unknown")
                self.assertNotIn("Python", self.run_it())
                self.program("python3", "#!/bin/sh\nexit 1\n")
                self.assertIn("This needs Python 3.11 or newer", self.run_it())
                shutil.rmtree(self.home / "Library")
                self.assertEqual(bridge(self.run_it()), "unknown", "no User Library")

    def test_the_alias_starts_the_panel_from_any_folder(self):
        terminal = shutil.which("zsh") or shutil.which("bash")
        for folder in ("KUMIJAY", "My music/Kumi (new)", "it's $HOME \"`x`\" \\ 100%"):
            for shell in SHELLS:
                with self.new_home(shell, folder):
                    self.run_it()
                    self.assertIn("kumijay is there already", self.run_it())
                    self.assertEqual(self.rc.read_text().count("kumijay="), 1)
                    # As in a new window: the file is read, then the command typed.
                    aliases = "" if terminal.endswith("zsh") else "shopt -s expand_aliases\n"
                    done = subprocess.run([terminal, "-c", f"{aliases}. ~/.zshrc\neval kumijay"], capture_output=True, text=True,
                                          env={"HOME": str(self.home), "PATH": "/usr/bin:/bin"})
                    self.assertEqual(done.stdout, "started: --panel\n", done.stderr)

    def test_a_kumijay_that_is_there_is_left(self):
        same = ['alias kumijay="CHECKOUT/target/release/kumi --panel"', "alias kumijay='CHECKOUT/target/release/kumi --panel'  ",
                "  alias kumijay='~/KUMIJAY/target/release/kumi --panel'", 'alias kumijay="$HOME/KUMIJAY/target/release/kumi --panel"',
                "alias kumijay='${HOME}/KUMIJAY/target/release/kumi --panel'"]
        other = ['alias kumijay="/elsewhere/target/release/kumi --panel"', "alias ll='ls -l' kumijay='kumi'",
                 "kumijay() { kumi --panel; }", "function kumijay { kumi --panel; }", "[ -d /x ] && alias kumijay=kumi",
                 'alias kumijay="CHECKOUT/target/release/kumi"']
        for lines, words in ((same, "starts this Kumi"), (other, "There is another kumijay")):
            for text in lines:
                for shell in SHELLS:
                    with self.new_home(shell):
                        text_here = "export A=1\n" + text.replace("CHECKOUT", str(self.checkout))
                        self.rc.write_text(text_here)
                        said = self.run_it()
                        self.assertIn(words, said, text)
                        self.assertEqual(self.rc.read_text(), text_here)
                        if lines is other:
                            self.assertIn("  " + self.alias(), said)
                            self.assertIn(f"     {self.checkout}/target/release/kumi --panel\n", said)

    def test_the_rest_of_zshrc_stays_as_it_was(self):
        for before in (b"", b"export A=1\n", b"export A=1", b"# alias kumijay=old\nalias kumijay2=x\n", b"export A='\xe9\xff'\n\n"):
            for shell in SHELLS:
                with self.new_home(shell):
                    real = self.home / "dotfiles"
                    real.write_bytes(before)
                    self.rc.symlink_to(real)
                    self.run_it()
                    self.assertTrue(self.rc.is_symlink())
                    end = b"\n" if before and not before.endswith(b"\n") else b""
                    self.assertEqual(real.read_bytes(), before + end + self.alias().encode())
        for shell in SHELLS:
            with self.new_home(shell):
                self.rc.mkdir()
                self.assertIn("couldn't be written", self.run_it())

    def test_kumi_still_says_and_finds_these(self):
        live = "daws/ableton/kumi-daw-ableton/src/app"
        for file, words in {
                "crates/kumi/src/panel.rs": ("Kumi put {put} in your User Library: {}.", "Kumi already had {had} in your User Library: {}.",
                                             "It already had {had} there", "Kumi couldn't find Live's User Library"),
                f"{live}/folders.rs": ("AbletonMcpBridge/bridge-reference.json", "KUMI_REMOTE_SCRIPTS_DIR"),
                f"{live}/provider.rs": ("Link, Tempo & MIDI and set a Control Surface to AbletonMcpBridge",)}.items():
            for said in words:
                self.assertIn(said, (ROOT / file).read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
