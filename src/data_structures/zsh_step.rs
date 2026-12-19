use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::context::Context;
use crate::data_structures::Step;
use crate::install;
use crate::output::Status;
use crate::programs;
use crate::system::{self, Platform};

/// The p10k config this setup was captured from (`p10k configure`: lean, nerdfont-v3,
/// 1 line, transient prompt, instant prompt quiet).
const P10K_CONFIG: &str = include_str!("../../assets/p10k.zsh");

const INSTANT_PROMPT: &str = r#"# Enable Powerlevel10k instant prompt. Should stay close to the top of ~/.zshrc.
# Initialization code that may require console input (password prompts, [y/n]
# confirmations, etc.) must go above this block; everything else may go below.
if [[ -r "${XDG_CACHE_HOME:-$HOME/.cache}/p10k-instant-prompt-${(%):-%n}.zsh" ]]; then
  source "${XDG_CACHE_HOME:-$HOME/.cache}/p10k-instant-prompt-${(%):-%n}.zsh"
fi

"#;

const THEME_LINE: &str = r#"ZSH_THEME="powerlevel10k/powerlevel10k""#;
const P10K_SOURCE: &str = "\n# To customize prompt, run `p10k configure` or edit ~/.p10k.zsh.\n[[ ! -f ~/.p10k.zsh ]] || source ~/.p10k.zsh\n";

/// zsh as the login shell, oh-my-zsh, powerlevel10k with the bundled `~/.p10k.zsh`, and a
/// Nerd Font for the icons. `.zshrc` is patched in place, never replaced, so machine-specific
/// lines in it survive.
pub struct ZshStep;

impl Step for ZshStep {
    fn id(&self) -> &'static str {
        "zsh"
    }

    fn label(&self, _ctx: &Context) -> String {
        "zsh + oh-my-zsh + powerlevel10k".into()
    }

    fn supports(&self, platform: &Platform) -> bool {
        platform.is_linux()
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        install::ensure_system_package(ctx, "zsh", "zsh", "zsh", &["--version"])?;
        if !install::skip_config(ctx, "login shell", "login shell") {
            login_shell(ctx)?;
        }

        let omz_dir = std::env::var_os("ZSH")
            .map(PathBuf::from)
            .unwrap_or_else(|| ctx.platform.home.join(".oh-my-zsh"));
        let custom_dir = std::env::var_os("ZSH_CUSTOM")
            .map(PathBuf::from)
            .unwrap_or_else(|| omz_dir.join("custom"));
        ctx.out.phase("oh-my-zsh");
        install::ensure_git_checkout(
            ctx,
            "oh-my-zsh",
            "https://github.com/ohmyzsh/ohmyzsh.git",
            &omz_dir,
        )?;
        ctx.out.phase("powerlevel10k");
        let p10k_dir = custom_dir.join("themes").join("powerlevel10k");
        install::ensure_git_checkout(
            ctx,
            "powerlevel10k",
            "https://github.com/romkatv/powerlevel10k.git",
            &p10k_dir,
        )?;

        ctx.out.phase("~/.zshrc");
        if !install::skip_config(ctx, "zshrc", "~/.zshrc") {
            zshrc(ctx, &omz_dir)?;
        }
        ctx.out.phase("~/.p10k.zsh (prompt configuration)");
        let p10k_path = ctx.platform.home.join(".p10k.zsh");
        install::ensure_file(ctx, "p10k config", &p10k_path, P10K_CONFIG)?;

        ctx.out.phase("Nerd Font (prompt icons)");
        nerd_font(ctx)
    }
}

fn login_shell(ctx: &mut Context) -> Result<()> {
    ctx.out.phase("Login shell");
    let user = programs::capture("id", &["-un"])
        .map(|run| run.stdout.trim().to_string())
        .unwrap_or_else(system::user_name);
    let current = programs::capture("getent", &["passwd", &user])
        .and_then(|run| run.stdout.trim().rsplit(':').next().map(str::to_string))
        .unwrap_or_default();
    if current.ends_with("/zsh") {
        ctx.out.ok(&format!("login shell is {current}"));
        ctx.out
            .record("login shell", Status::UpToDate, "", &current);
        return Ok(());
    }
    let Some(zsh) = programs::find_program("zsh") else {
        if ctx.dry_run() {
            ctx.out
                .act("would make zsh the login shell (chsh) once it is installed");
            ctx.out
                .record("login shell", Status::WouldUpdate, "", "zsh");
        }
        return Ok(());
    };
    let zsh = zsh.to_string_lossy().into_owned();
    if ctx.args.no_chsh {
        ctx.out.skip(&format!(
            "login shell is {current}; not changing it (--no-chsh)"
        ));
        ctx.out.record(
            "login shell",
            Status::Skipped,
            "",
            &format!("{current} (--no-chsh)"),
        );
        return Ok(());
    }
    if ctx.dry_run() {
        ctx.out.act(&format!("would run: chsh -s {zsh}"));
        ctx.out.record(
            "login shell",
            Status::WouldUpdate,
            "",
            &format!("{current} -> {zsh}"),
        );
        return Ok(());
    }
    // Through sudo with an explicit user: plain `chsh` asks for the user's own password on
    // stdin, which the TUI cannot hand over, while sudo reuses the credentials it confirmed
    // up front (`sudo -v`).
    let chsh = ["chsh", "-s", zsh.as_str(), user.as_str()];
    let (program, args): (&str, &[&str]) = if programs::is_root() {
        (chsh[0], &chsh[1..])
    } else {
        ("sudo", &chsh)
    };
    ctx.out.info(&format!("{program} {}", args.join(" ")));
    let run = programs::run_attached(program, args)?;
    if !run.success() {
        bail!(
            "{program} {} failed with exit code {}",
            args.join(" "),
            run.code
        );
    }
    ctx.out.ok(&format!(
        "login shell changed to {zsh} (takes effect at the next login)"
    ));
    ctx.out.record(
        "login shell",
        Status::Updated,
        "",
        &format!("{current} -> {zsh}"),
    );
    Ok(())
}

fn zshrc(ctx: &mut Context, omz_dir: &Path) -> Result<()> {
    let path = ctx.platform.home.join(".zshrc");
    let existing = fs::read_to_string(&path).ok();
    let template = omz_dir.join("templates").join("zshrc.zsh-template");
    let original = match &existing {
        // A .zshrc that never loads oh-my-zsh cannot be patched into this setup; start over
        // from the template (the old file is kept as a backup by the write below).
        Some(text) if !text.contains("oh-my-zsh.sh") => match fs::read_to_string(&template) {
            Ok(template_text) => {
                ctx.out.info("~/.zshrc does not load oh-my-zsh; rebuilding it from the oh-my-zsh template (old file backed up)");
                template_text
            }
            Err(_) if ctx.dry_run() => {
                ctx.out
                    .act("would rebuild ~/.zshrc from the oh-my-zsh template");
                ctx.out
                    .record("zshrc", Status::WouldUpdate, "", "rebuild from template");
                return Ok(());
            }
            Err(err) => bail!(
                "cannot read the oh-my-zsh template {}: {err}",
                template.display()
            ),
        },
        Some(text) => text.clone(),
        None => match fs::read_to_string(&template) {
            Ok(text) => {
                ctx.out
                    .info("no ~/.zshrc yet; starting from the oh-my-zsh template");
                text
            }
            Err(_) if ctx.dry_run() => {
                ctx.out
                    .act("would create ~/.zshrc from the oh-my-zsh template");
                ctx.out.record("zshrc", Status::WouldInstall, "", "");
                return Ok(());
            }
            Err(err) => bail!(
                "cannot read the oh-my-zsh template {}: {err}",
                template.display()
            ),
        },
    };

    let mut text = original.clone();
    let mut changes = Vec::new();
    if !text.contains("p10k-instant-prompt") {
        text = format!("{INSTANT_PROMPT}{text}");
        changes.push("p10k instant prompt");
    }
    if set_theme(&mut text) {
        changes.push("ZSH_THEME=powerlevel10k");
    }
    // A hand-written `source .../powerlevel10k.zsh-theme` loads the theme a second time once
    // ZSH_THEME selects it; drop it.
    let before = text.lines().count();
    text = text
        .lines()
        .filter(|line| {
            let line = line.trim();
            !(line.starts_with("source ")
                && line.ends_with("themes/powerlevel10k/powerlevel10k.zsh-theme"))
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    if text.lines().count() != before {
        changes.push("removed duplicate powerlevel10k source line");
    }
    if !text.contains(".p10k.zsh") {
        text.push_str(P10K_SOURCE);
        changes.push("source ~/.p10k.zsh");
    }

    if existing.is_none() {
        if ctx.dry_run() {
            ctx.out.act("would write ~/.zshrc");
            ctx.out.record("zshrc", Status::WouldInstall, "", "");
            return Ok(());
        }
        fs::write(&path, &text)?;
        ctx.out.ok("wrote ~/.zshrc");
        ctx.out
            .record("zshrc", Status::Installed, "", &path.display().to_string());
    } else if changes.is_empty() && existing.as_deref() == Some(original.as_str()) {
        ctx.out
            .ok("~/.zshrc already loads oh-my-zsh with powerlevel10k");
        ctx.out.record("zshrc", Status::UpToDate, "", "");
    } else {
        if existing.as_deref() != Some(original.as_str()) {
            changes.insert(0, "rebuilt from the oh-my-zsh template");
        }
        let reason = changes.join(", ");
        install::write_if_changed(ctx, &path, &text, &reason)?;
        let status = if ctx.dry_run() {
            Status::WouldUpdate
        } else {
            Status::Updated
        };
        ctx.out.record("zshrc", status, "", &reason);
    }
    install::add_omz_plugins(ctx, &path, &["git"])
}

/// Points the first `ZSH_THEME=` line at powerlevel10k (or adds one before oh-my-zsh is
/// sourced). Returns whether the text changed.
fn set_theme(text: &mut String) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let theme_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("ZSH_THEME="));
    let new_lines: Vec<String> = match theme_index {
        Some(index) if lines[index].trim() == THEME_LINE => return false,
        Some(index) => lines
            .iter()
            .enumerate()
            .map(|(number, line)| {
                if number == index {
                    THEME_LINE.to_string()
                } else {
                    line.to_string()
                }
            })
            .collect(),
        None => {
            let source_index = lines
                .iter()
                .position(|line| line.trim().starts_with("source $ZSH/oh-my-zsh.sh"));
            let mut new: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
            match source_index {
                Some(index) => new.insert(index, THEME_LINE.to_string()),
                None => new.push(THEME_LINE.to_string()),
            }
            new
        }
    };
    *text = new_lines.join("\n") + "\n";
    true
}

fn nerd_font(ctx: &mut Context) -> Result<()> {
    if ctx.platform.is_wsl {
        ctx.out.info("WSL: the terminal runs on Windows, which renders the font; the Windows prompt step installs it there.");
        return Ok(());
    }
    let Some(list) = programs::capture("fc-list", &[":", "family"]) else {
        ctx.out
            .info("fontconfig (fc-list) not found; skipping the font check (headless system?).");
        return Ok(());
    };
    if let Some(family) = list.stdout.lines().find(|line| line.contains("Nerd Font")) {
        let family = family
            .split(',')
            .next()
            .unwrap_or(family)
            .trim()
            .to_string();
        ctx.out.ok(&format!("a Nerd Font is installed ({family})"));
        ctx.out.record("Nerd Font", Status::UpToDate, "", &family);
        return Ok(());
    }

    let target = ctx.platform.home.join(".local/share/fonts/MesloNerdFont");
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would install Meslo Nerd Font into {}",
            target.display()
        ));
        ctx.out
            .record("Nerd Font", Status::WouldInstall, "", "Meslo");
        return Ok(());
    }
    let tag = ctx.github_latest_tag("ryanoasis/nerd-fonts")?;
    let url = format!("https://github.com/ryanoasis/nerd-fonts/releases/download/{tag}/Meslo.zip");
    let dir = system::temp_dir("font")?;
    let archive = dir.join("Meslo.zip");
    let result = ctx.download(&url, &archive).and_then(|()| {
        system::extract_zip(&archive, &target, |name| {
            let file = name.rsplit('/').next().unwrap_or(name);
            file.ends_with(".ttf").then(|| PathBuf::from(file))
        })
    });
    let _ = fs::remove_dir_all(&dir);
    let count = result?;
    programs::capture("fc-cache", &["-f"]);
    ctx.out.ok(&format!(
        "installed {count} Meslo Nerd Font files into {}",
        target.display()
    ));
    ctx.out
        .info("select \"MesloLGS Nerd Font\" (or any Nerd Font) in your terminal's settings");
    ctx.out
        .record("Nerd Font", Status::Installed, &tag, "Meslo");
    Ok(())
}
