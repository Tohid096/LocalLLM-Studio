# Publishing LocalLLM Studio to GitHub (step-by-step)

This guide takes you from this ZIP to a public, MIT-licensed GitHub
repository with screenshots, badges and a tagged release that hosts the
Windows installer. No prior Git knowledge assumed. Commands are for Windows
PowerShell (and work the same in Git Bash / Linux terminals unless noted).

> Short version: `git init` → `git add .` → `git commit` → create repo on
> github.com → `git push` → replace the `YOUR-USERNAME` placeholder →
> publish a release with the Setup .exe + portable zip. The sections below
> walk through each part.

---

## 0. What you will publish

```
Source code (this repo)           ~9.5 MB -> GitHub repository
  ├─ Rust backend (src-tauri/)            incl. Mirage engine static libs
  ├─ UI (renderer/)                       no build step, vendor libs bundled
  └─ docs + CI (.github/, *.md)
Screenshots (screenshots/*)        ~3.5 MB -> part of the repo (used by README.md)
Engine binaries (engines/)        ~186 MB   -> NOT pushed (gitignored, fetched
                                               by scripts/get-engines.ps1)
Installer (Setup-4.8.0.exe)       ~40 MB   -> attached to a GitHub Release
Portable (Portable-4.8.0.zip)     ~79 MB   -> attached to the same release
```

The `.gitignore` in this project already excludes `src-tauri/target/`,
`engines/` binaries and runtime junk, so `git add .` stays clean.
The MIT `LICENSE` file is already included — **do not add another license
on GitHub's web page** (it would conflict).

## 1. One-time setup

1. Create a free account at <https://github.com/signup>.
2. Install Git for Windows: <https://git-scm.com/download/win>
   (accept the defaults; "Git from the command line and also from
   3rd-party software" is fine).
3. Identify yourself in a terminal:

   ```powershell
   git config --global user.name  "Your Name"
   git config --global user.email "you@example.com"
   git config --global init.defaultBranch main
   ```

## 2. Create the local repository

```powershell
# extract this ZIP, then:
cd path\to\LocalLLM-Studio

git init
git add .
git status          # sanity check: no src-tauri/target/, no engines/*.dll
git commit -m "LocalLLM Studio v4.8.0: offline LLM/vision chat, agent mode, PDF reading, image generation (Rust + Tauri 2)"
```

> If `git status` lists `src-tauri/target` or big `.dll/.exe` files, your
> `.gitignore` is missing — re-extract the ZIP.

## 3. Create the GitHub repository

1. In a browser: <https://github.com/new> (or the **+** → *New repository*).
2. Repository name: `LocalLLM-Studio` (any name works).
3. Description: `Offline AI studio for Windows — LLM + vision chat, agent mode, PDF reading, image generation. Vulkan/CUDA accelerated. Rust + Tauri 2. MIT.`
4. Visibility: **Public** (open source). Private also works.
5. **Leave every checkbox unticked** — no README, no .gitignore, no license
   (all three already exist in your folder; adding them here creates
   conflicts you would have to resolve).
6. Click **Create repository**.

## 4. Push the code

GitHub shows you a URL. Use it (spaces in the angle brackets replaced):

```powershell
git remote add origin https://github.com/<your-username>/LocalLLM-Studio.git
git branch -M main
git push -u origin main
```

**Authentication** — the first `git push` asks you to sign in:
- Git for Windows opens a browser window → "Sign in with GitHub" → done.
- If your setup asks for a *password* instead, GitHub needs a **Personal
  Access Token**: <https://github.com/settings/tokens> → *Generate new token
  (classic)* → tick `repo` → copy the token and paste it as the password.

Refresh the repository page — your source tree, screenshots and the
README (with badges) are now public.

## 5. Activate the badges and dynamic shields

The README ships with two kinds of badges:

- **Static shields** (version, MIT, Windows, Tauri, Rust, llama.cpp,
  offline…) work immediately — nothing to do.
- **Dynamic badges** (stars / forks / issues / last commit / CI / download
  links) contain the placeholder `YOUR-USERNAME`. Replace it once with your
  real GitHub username:

  ```powershell
  # from inside the repo folder (PowerShell, one time):
  (Get-Content README.md) -replace 'YOUR-USERNAME', 'your-github-username' |
    Set-Content README.md

  git add README.md
  git commit -m "README: point badges and links at this repository"
  git push
  ```

  In any editor you can also do a manual find-and-replace of
  `YOUR-USERNAME` → your username (13 occurrences in README.md).

After the first CI run finishes, the `CI` badge in the badge block turns
green automatically (workflow: `.github/workflows/ci.yml` — it
syntax-checks every JS file and validates the repo layout on each push).

## 6. Tag the release and upload the binaries

```powershell
git tag -a v4.8.0 -m "LocalLLM Studio 4.8.0"
git push origin v4.8.0
```

Then attach the binaries so users get a one-click download:

1. Repo page → **Releases** → **Draft a new release**.
2. "Choose a tag" → `v4.8.0` (already pushed) → title: `LocalLLM Studio 4.8.0`.
3. Write release notes — a good template:

   ```markdown
   ## LocalLLM Studio v4.8.0

   Offline LLM + vision chat, agent mode with file tools, PDF reading and
   image generation for Windows. 100% local, one small Rust exe, MIT.

   ### Highlights
   - Completely new responsive UI (collapsible sidebar + drawers)
   - Agent mode: list / read / write / search files inside a project folder
   - Vision Bridge: any chat model can "see" images via the built-in Mirage engine
   - Image Studio: Z-Image Turbo, FLUX.3 Image Klein, DreamShaper 8 and more
   - Syntax highlighting + textbook math (KaTeX) in chat
   - llama.cpp b13171 / stable-diffusion.cpp master-1233, Vulkan + optional CUDA pack

   ### Install
   Download `LocalLLM-Studio-Setup-4.8.0.exe` below, run it (no admin),
   pick a model in the Models tab and start chatting. Everything stays on
   your PC. Prefer no installer? Take `LocalLLM-Studio-Portable-4.8.0.zip`.
   ```

4. Drag **both** `LocalLLM-Studio-Setup-4.8.0.exe` and
   `LocalLLM-Studio-Portable-4.8.0.zip` into the *Attach binaries* area —
   GitHub allows files up to 2 GB per release asset.
5. **Publish release**.

The big blue **Download** badge at the top of the README now points users
straight to this release.

> Tip: your built binaries are `work\v48\LocalLLM-Studio\build-4.8.0\out\`
> — `LocalLLM-Studio-Setup-4.8.0.exe` (~40 MB) and
> `LocalLLM-Studio-Portable-4.8.0.zip` (~79 MB).

## 7. Make the repo presentable (2 minutes, GitHub web UI)

- **About** (top right of repo page): add description, website link and
  topics: `llm`, `llama-cpp`, `stable-diffusion`, `tauri`, `rust`, `vulkan`,
  `agent`, `offline-ai`, `windows`, `mit-license`.
- **Settings → General → Features**: enable *Issues* and *Discussions*
  (disable *Wikis* if you don't need it).
- Screenshots live in `screenshots/` — you can drag them into release notes
  or issues; the README already embeds all of them.

## 8. Day-to-day workflow after the first release

```powershell
git switch -c feature/new-engine      # work on a branch
...edit files...
git add . && git commit -m "Add new engine"
git push -u origin feature/new-engine # then open a Pull Request on GitHub
git switch main && git merge feature/new-engine   # or merge via the web UI
```

New version? Bump `version` in **both** `src-tauri/tauri.conf.json` and
`src-tauri/Cargo.toml`, rebuild, commit, then repeat step 6 with the new
tag (`v4.8.1`, `v4.9.0`, …). Keep tags and release numbers in sync.

## 9. Troubleshooting

| Problem | Fix |
|---|---|
| `git push` hangs / asks for a password repeatedly | Use a Personal Access Token (step 4) or set up SSH keys: <https://docs.github.com/authentication/connecting-to-github-with-ssh> |
| `warning: LF will be replaced by CRLF` | Harmless. `.gitattributes` keeps the checkout consistent; ignore the warning. |
| `remote: fatal: pack exceeds maximum size` | You committed `engines/` or `src-tauri/target/` by accident. Run: `git rm -r --cached engines src-tauri/target` → commit → push. |
| Badges show `YOUR-USERNAME` instead of numbers | Step 5 wasn't done — replace the placeholder in README.md and push. |
| CI badge is red | Open the *Actions* tab and read the log. You can also delete `.github/workflows/ci.yml` and push to disable CI entirely. |
| Screenshots don't show in the README | They must stay inside the repo at `screenshots/…` (relative links). If you moved them, update the `<img src="screenshots/…">` paths. |
| Want the engines in the repo anyway | Not recommended (186 MB of binaries). Host them as release assets instead, or use Git LFS: <https://git-lfs.com>. |
| I push but see two licenses / two READMEs | You ticked "Add a README/LICENSE" when creating the repo. `git pull origin main --allow-unrelated-histories`, resolve conflicts keeping your versions, push. |

## 10. License summary (MIT)

Anyone can use, copy, modify, merge, publish, distribute, sublicense and
sell this software, as long as they include the copyright notice and the
MIT permission notice. It is provided "as is", with no warranty. Full text:
[LICENSE](LICENSE).
