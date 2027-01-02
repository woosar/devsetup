# Setting up the GitHub CLI (gh)

This repo's workflow (issues, branches, pull requests) runs through `gh`, the GitHub CLI. Install it once per machine and log in.

## 1. Install

### Windows

```powershell
winget install --id GitHub.cli
```

Close and reopen the terminal (and your IDE, if it has a built-in terminal) so `gh` is on the `PATH`.

You can also use the MSI installer from the [releases page](https://github.com/cli/cli/releases/latest).

### macOS

```sh
brew install gh
```

### Linux (Debian, Ubuntu)

```sh
(type -p wget >/dev/null || (sudo apt update && sudo apt install wget -y)) \
  && sudo mkdir -p -m 755 /etc/apt/keyrings \
  && out=$(mktemp) && wget -nv -O"$out" https://cli.github.com/packages/githubcli-archive-keyring.gpg \
  && cat "$out" | sudo tee /etc/apt/keyrings/githubcli-archive-keyring.gpg > /dev/null \
  && sudo chmod go+r /etc/apt/keyrings/githubcli-archive-keyring.gpg \
  && echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/githubcli-archive-keyring.gpg] https://cli.github.com/packages stable main" \
     | sudo tee /etc/apt/sources.list.d/github-cli.list > /dev/null \
  && sudo apt update \
  && sudo apt install gh -y
```

For other distributions, see the [official Linux instructions](https://github.com/cli/cli/blob/trunk/docs/install_linux.md).

Check the install:

```sh
gh --version
```

## 2. Log in

```sh
gh auth login
```

Answer the prompts:

1. **Where do you use GitHub?** GitHub.com
2. **Preferred protocol for Git operations?** HTTPS
3. **Authenticate Git with your GitHub credentials?** Yes
4. **How would you like to authenticate?** Login with a web browser. Copy the one-time code, press Enter, and paste the code in the browser.

## 3. Let git use gh's credentials

```sh
gh auth setup-git
```

Now `git push` and `git pull` over HTTPS use the same login.

devsetup's `gh` step also installs [gh-stack](https://github.com/github/gh-stack), the extension for stacked pull requests, but only after the login. Run devsetup once more, or install it yourself:

```sh
gh extension install github/gh-stack
```

## 4. Verify

```sh
gh auth status
gh repo view woosar/devsetup
```

`gh auth status` should show `Logged in to github.com account <you>`, and `gh repo view` should print the repo's description.

## Keeping it current

- Windows: `winget upgrade --id GitHub.cli`
- macOS: `brew upgrade gh`
- Linux: `sudo apt update && sudo apt install gh`

## Troubleshooting

- **`gh: command not found` right after installing:** the terminal still has the old `PATH`. Open a new one.
- **`git push` asks for a password:** run `gh auth setup-git` again.
- **A token expired or lost access:** run `gh auth refresh`, or `gh auth logout` followed by `gh auth login`.
