"""Compiles, without running them, the scripts Nox sends to Music.

The text comes from src/mac/media.rs itself, so a change there is what gets compiled.
Spotify is left out: its terms only compile on a Mac that has Spotify.
"""
import pathlib
import re
import shutil
import subprocess
import sys

source = pathlib.Path("src/mac/media.rs").read_text()


def one(pattern):
    found = re.findall(pattern, source, re.S)
    if len(found) != 1:
        sys.exit(f"expected one match, got {len(found)}: {pattern}")
    return found[0]


shell = one(r'fn script\(.*?format!\(\s*r#"(.*?)"#')
body = one(r'let body = format!\(\s*r#"(\{command\}.*?)"#')
modes = one(r'let modes = match p \{\s*Player::Music => \{\s*r#"(.*?)"#')
commands = {
    "read": "",
    "previous": "previous track",
    "play": "playpause",
    "next": "next track",
    "seek": "set player position to ((duration of current track) * 50 / 100)",
    "shuffle": one(r'Player::Music => "(try\\nset shuffle enabled.*?)"').replace("\\n", "\n"),
    "repeat": one(r'Player::Music => r#"(try\nif song repeat.*?)"#'),
}
out = pathlib.Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
failed = 0
for name, command in commands.items():
    if command:
        command = f"try\n{command}\nend try"
    filled = body.replace("{command}", command).replace("{modes}", modes).replace("{mul}", "1000")
    text = shell.replace("{id}", "com.apple.Music").replace("{body}", filled)
    path = out / f"{name}.applescript"
    path.write_text(text + "\n")
    if shutil.which("osacompile"):
        done = subprocess.run(
            ["osacompile", "-o", str(out / f"{name}.scpt"), str(path)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        failed += done.returncode != 0
        print(name, "compiled" if done.returncode == 0 else f"FAILED {done.stderr.strip()}")
    else:
        print(name, "written, not compiled: no osacompile here")
sys.exit(1 if failed else 0)
