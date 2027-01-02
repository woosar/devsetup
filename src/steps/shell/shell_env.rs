use std::fs;
use std::path::Path;

use anyhow::Result;

use crate::context::Context;
use crate::options::THEME_SLUGS;
use crate::output::Status;

const OPEN: &str = "# >>> devsetup >>>";
const CLOSE: &str = "# <<< devsetup <<<";
pub fn label(_ctx: &Context) -> String {
    "Shell config (PATH, toolchain env, kubeconfig, colour theme) in ~/.zshrc / ~/.bashrc / ~/.profile".into()
}

/// The block `setup-kubectl.sh` used to write; this step supersedes it.
const LEGACY_OPEN: &str = "# >>> kubectl/kubectx setup >>>";
const LEGACY_CLOSE: &str = "# <<< kubectl/kubectx setup <<<";
const FPATH_MARK: &str = "# kubectl/kubectx: completions on fpath (must precede compinit)";
const FPATH_LINE: &str = r#"fpath=("$HOME/.local/share/zsh/completions" $fpath)"#;

const COMMON: &str = r#"# Managed by devsetup and rewritten on every run -- put your own lines outside this block.
# Moves (or adds) a directory to the front of PATH, so ~/.local/bin beats an older system
# copy (e.g. /usr/bin/protoc). POSIX sh, so the same lines work in ~/.profile.
devsetup_path_prepend() {
  [ -d "$1" ] || return 0
  devsetup_rest=":$PATH:"
  while case "$devsetup_rest" in *":$1:"*) true ;; *) false ;; esac; do
    devsetup_rest="${devsetup_rest%%:"$1":*}:${devsetup_rest#*:"$1":}"
  done
  devsetup_rest="${devsetup_rest#:}"
  devsetup_rest="${devsetup_rest%:}"
  PATH="$1${devsetup_rest:+:$devsetup_rest}"
  unset devsetup_rest
}
devsetup_path_prepend "$HOME/.local/bin"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if [ -x "$HOME/.dotnet/dotnet" ]; then
  export DOTNET_ROOT="$HOME/.dotnet"
  devsetup_path_prepend "$HOME/.dotnet"
  devsetup_path_prepend "$HOME/.dotnet/tools"
fi
export PATH
unset -f devsetup_path_prepend
"#;

const NVM: &str = r#"
export NVM_DIR="${NVM_DIR:-$HOME/.nvm}"
[ -s "$NVM_DIR/nvm.sh" ] && . "$NVM_DIR/nvm.sh"
"#;

/// Split kubeconfig: ~/.kube/config is the write target (current-context, `kubectl config
/// set-*`); every *.yaml in ~/.kube/config.d is merged on top, first file to define a name wins.
const KUBE_ZSH: &str = r#"
# Split kubeconfig: ~/.kube/config is the WRITE TARGET; every *.yaml in ~/.kube/config.d
# is merged on top, one file per cluster. First file to define a name wins.
kubeconfig_rebuild() {
  local -a files
  files=("$HOME/.kube/config" "$HOME"/.kube/config.d/*.yaml(N))
  export KUBECONFIG="${(j.:.)files}"
}
[ -d "$HOME/.kube/config.d" ] && kubeconfig_rebuild
"#;

const KUBE_BASH: &str = r#"
# Split kubeconfig: ~/.kube/config is the WRITE TARGET; every *.yaml in ~/.kube/config.d
# is merged on top, one file per cluster. First file to define a name wins.
kubeconfig_rebuild() {
  local f files="$HOME/.kube/config"
  for f in "$HOME"/.kube/config.d/*.yaml; do
    [ -e "$f" ] && files="$files:$f"
  done
  export KUBECONFIG="$files"
}
[ -d "$HOME/.kube/config.d" ] && kubeconfig_rebuild
"#;

/// Loads devsetup's theme file and defines `theme`; `{themes}` is filled in. POSIX + `local`,
/// so zsh and bash share it.
const THEME: &str = r#"
# Colour theme: devsetup writes ~/.config/devsetup/theme.sh, which recolours the terminal.
# `theme` lists the themes, `theme <name>` switches (via devsetup) and applies it right away.
devsetup_theme_apply() { [ -r "$HOME/.config/devsetup/theme.sh" ] && . "$HOME/.config/devsetup/theme.sh"; }
theme() {
  local dir="$HOME/.config/devsetup" bin current name
  if [ $# -eq 0 ]; then
    current=$(cat "$dir/theme" 2>/dev/null)
    for name in {themes}; do
      if [ "$name" = "$current" ]; then echo "* $name"; else echo "  $name"; fi
    done
    echo "usage: theme <name>"
    return 0
  fi
  bin=$(command -v devsetup 2>/dev/null) || bin=$(cat "$dir/exe" 2>/dev/null)
  if [ -z "$bin" ] || [ ! -x "$bin" ]; then
    echo "theme: devsetup not found (not on PATH, no $dir/exe)" >&2
    return 1
  fi
  "$bin" --only theme --theme "$1" --skip-updates --no-log && devsetup_theme_apply
}
"#;

/// zsh: apply once the first prompt is drawn (after powerlevel10k's instant prompt, which
/// would otherwise hold back start-up output) and complete theme names.
const THEME_ZSH: &str = r#"autoload -Uz add-zsh-hook
devsetup_theme_once() { add-zsh-hook -d precmd devsetup_theme_once; devsetup_theme_apply; }
add-zsh-hook precmd devsetup_theme_once
_devsetup_theme() { compadd {themes}; }
(( $+functions[compdef] )) && compdef _devsetup_theme theme
"#;

const THEME_BASH: &str = r#"devsetup_theme_apply
complete -W "{themes}" theme
"#;

/// Decided at shell start-up, because the same user can log in to Wayland and X11 sessions.
const CLIP_ALIAS: &str = r#"# xclip only reaches the X11 clipboard, so Wayland needs wl-copy.
if [ -n "$WAYLAND_DISPLAY" ] && command -v wl-copy >/dev/null 2>&1; then
  alias clip='wl-copy'
elif command -v xclip >/dev/null 2>&1; then
  alias clip='xclip -selection clipboard'
fi
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shell {
    Zsh,
    Bash,
    /// `~/.profile`: login shells, the desktop session and the IDEs it starts. PATH part only.
    Profile,
}

/// Keeps one managed block in `~/.zshrc` and `~/.bashrc` (the PATH part also in `~/.profile`) with PATH, cargo, .NET, nvm and
/// the kubeconfig wiring. Every piece checks at shell start-up whether its tool exists, so
/// the block is the same no matter which steps ran, and `--only` can never drop a part.
pub fn run(ctx: &mut Context) -> Result<()> {
    let home = ctx.home().to_path_buf();
    let zshrc = home.join(".zshrc");
    if zshrc.is_file() {
        update_rc(ctx, &zshrc, Shell::Zsh)?;
    } else {
        ctx.info("no ~/.zshrc; skipping it");
    }
    // bash is always there, and scripts or other users may still start it.
    update_rc(ctx, &home.join(".bashrc"), Shell::Bash)?;
    // Programs not started from an interactive shell (desktop, IDEs) only read this one.
    update_rc(ctx, &home.join(".profile"), Shell::Profile)
}

fn update_rc(ctx: &mut Context, path: &Path, shell: Shell) -> Result<()> {
    let tool = format!(
        "shell config ({})",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    let original = fs::read_to_string(path).unwrap_or_default();

    let mut text = remove_block(&original, LEGACY_OPEN, LEGACY_CLOSE);
    let migrated = text != original;
    let foreign = remove_block(&text, OPEN, CLOSE);

    let mut body = String::from(COMMON);
    if shell != Shell::Profile {
        add_interactive_parts(&mut body, &foreign, shell);
    }
    let block = format!("{OPEN}\n{body}{CLOSE}\n");

    // Replace the block in place so its position (relative to the user's lines) is kept.
    text = match (text.find(OPEN), text.find(CLOSE)) {
        (Some(start), Some(end)) if end > start => {
            let end = text[end..]
                .find('\n')
                .map(|offset| end + offset + 1)
                .unwrap_or(text.len());
            format!("{}{block}{}", &text[..start], &text[end..])
        }
        _ => {
            let separator = if text.is_empty() || text.ends_with("\n\n") {
                ""
            } else if text.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            format!("{text}{separator}{block}")
        }
    };

    // zsh: the completions directory must be on fpath before oh-my-zsh runs compinit.
    if shell == Shell::Zsh && !text.contains(".local/share/zsh/completions") {
        let payload = format!("{FPATH_MARK}\n{FPATH_LINE}\n\n");
        text = match text.find("source $ZSH/oh-my-zsh.sh") {
            Some(index) => {
                let line_start = text[..index]
                    .rfind('\n')
                    .map(|position| position + 1)
                    .unwrap_or(0);
                format!("{}{payload}{}", &text[..line_start], &text[line_start..])
            }
            None => format!("{payload}{text}"),
        };
    }

    if text == original {
        ctx.ok(&format!("{} is current", path.display()));
        ctx.record(&tool, Status::UpToDate, "", "");
        return Ok(());
    }
    let reason = if migrated {
        "replace the old kubectl/kubectx block with the devsetup block"
    } else {
        "devsetup block"
    };
    ctx.write_if_changed(path, &text, reason)?;
    let status = if ctx.dry_run() {
        Status::WouldUpdate
    } else {
        Status::Updated
    };
    ctx.record(&tool, status, "", reason);
    Ok(())
}

/// nvm, kubeconfig, the colour theme and aliases: for interactive shells only, never `~/.profile`.
fn add_interactive_parts(body: &mut String, foreign: &str, shell: Shell) {
    // Leave nvm alone when the file already loads it (e.g. lines the nvm installer added).
    if !foreign.contains("nvm.sh") {
        body.push_str(NVM);
    }
    body.push_str(if shell == Shell::Zsh {
        KUBE_ZSH
    } else {
        KUBE_BASH
    });
    let themes = THEME_SLUGS.join(" ");
    body.push_str(&THEME.replace("{themes}", &themes));
    body.push_str(
        &(if shell == Shell::Zsh {
            THEME_ZSH
        } else {
            THEME_BASH
        })
        .replace("{themes}", &themes),
    );
    let defines_alias = |name: &str| {
        foreign
            .lines()
            .any(|line| line.trim_start().starts_with(&format!("alias {name}=")))
    };
    // With zsh, oh-my-zsh's kubectl plugin already defines `k` (and ~100 more).
    let wanted: &[(&str, &str)] = if shell == Shell::Zsh {
        &[("kx", "kubectx"), ("kns", "kubens")]
    } else {
        &[("k", "kubectl"), ("kx", "kubectx"), ("kns", "kubens")]
    };
    let mut aliases: String = wanted
        .iter()
        .filter(|(name, _)| !defines_alias(name))
        .map(|(name, target)| format!("alias {name}={target}\n"))
        .collect();
    // `... | clip` copies to the clipboard (paste with Ctrl+V / Ctrl+Shift+V). Guarded, since
    // the clipboard step may not have run.
    if !defines_alias("clip") {
        aliases.push_str(CLIP_ALIAS);
    }
    if !aliases.is_empty() {
        body.push('\n');
        body.push_str(&aliases);
    }
}

/// Removes an `open` ... `close` marker block (inclusive) and one blank line before it.
#[must_use]
fn remove_block(text: &str, open: &str, close: &str) -> String {
    let mut result = Vec::new();
    let mut skipping = false;
    for line in text.lines() {
        if line.trim() == open {
            skipping = true;
            if result
                .last()
                .is_some_and(|previous: &&str| previous.trim().is_empty())
            {
                result.pop();
            }
            continue;
        }
        if skipping {
            if line.trim() == close {
                skipping = false;
            }
            continue;
        }
        result.push(line);
    }
    let mut joined = result.join("\n");
    if text.ends_with('\n') && !joined.is_empty() {
        joined.push('\n');
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interactive_parts(foreign: &str, shell: Shell) -> String {
        let mut body = String::new();
        add_interactive_parts(&mut body, foreign, shell);
        body
    }

    #[test]
    fn clip_uses_wl_copy_on_wayland_and_xclip_otherwise() {
        for shell in [Shell::Zsh, Shell::Bash] {
            let body = interactive_parts("", shell);
            let wayland = body.find("alias clip='wl-copy'").unwrap();
            let x11 = body
                .find("alias clip='xclip -selection clipboard'")
                .unwrap();
            assert!(wayland < x11);
        }
    }

    #[test]
    fn a_clip_alias_of_the_user_wins() {
        let foreign = "if true; then\n  alias clip='wl-copy'\nfi\n";
        assert!(!interactive_parts(foreign, Shell::Zsh).contains("alias clip="));
    }
}
