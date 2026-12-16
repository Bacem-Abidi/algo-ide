# AT# IDE

Éditeur, console et terminal intégré pour l'algorithmique tunisienne (`.algo`), basé sur
l'interpréteur [AT#](https://github.com/Bacem-Abidi/algo-interpreter).

## Installation

Chaque installateur installe **deux programmes** :

- `atsharp-ide` — l'IDE ;
- `atsharp` — la commande de l'interpréteur, utilisable depuis n'importe quel terminal.

### Windows — `.msi` (recommandé)

Téléchargez `atsharp-ide-x86_64-pc-windows-msvc.msi` depuis la page
[Releases](https://github.com/Bacem-Abidi/atsharp-ide/releases/latest). Il ajoute `atsharp` au `PATH`
(option « PATH Environment Variable ») et crée un raccourci **AT# IDE** dans le menu Démarrer.
Ouvrez un nouveau terminal : `atsharp --version`.

### Windows — PowerShell

```powershell
powershell -c "irm https://github.com/Bacem-Abidi/atsharp-ide/releases/latest/download/atsharp-ide-installer.ps1 | iex"
```

### Linux et macOS

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Bacem-Abidi/atsharp-ide/releases/latest/download/atsharp-ide-installer.sh | sh
```

`atsharp` et `atsharp-ide` sont placés dans `~/.cargo/bin`.

### Depuis les sources (Rust 1.76+)

```bash
git clone https://github.com/Bacem-Abidi/atsharp-ide.git
cd atsharp-ide
cargo install --path .
```

## Utilisation

```bash
atsharp-ide             # ouvre l'IDE
atsharp-ide ./mon_dossier
atsharp programme.algo  # exécute un fichier depuis le terminal
```

Raccourcis : `F5` / `Ctrl+R` exécuter · `Ctrl+S` enregistrer · `Ctrl+O` ouvrir · `Ctrl+Shift+O` ouvrir un dossier ·
`Ctrl+N` nouveau · `Ctrl+W` fermer l'onglet · `Ctrl+B` explorateur · `Ctrl+J` panneau du bas · `Ctrl+Q` quitter.

## Version de l'interpréteur

La version d'`atsharp` livrée (dans l'IDE comme dans la commande) est celle de la dépendance
`atsharp` de `Cargo.toml`. Pour la mettre à jour :

```bash
# Cargo.toml : tag = "vX.Y.Z"
cargo update -p atsharp
cargo test
```

puis publier une nouvelle version de l'IDE (voir ci-dessous).

## Publier une version

```bash
# 1. changer `version` dans Cargo.toml, committer
git tag v1.0.0
git push --tags
```

Le workflow `release.yml` (cargo-dist) construit les binaires, les installateurs et crée la Release GitHub.

## Développement

Voir [ARCHITECTURE.md](ARCHITECTURE.md). `cargo test`, `cargo clippy --all-targets`, `cargo fmt`.
